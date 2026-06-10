use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;

use crate::db;
use crate::state::TuiEvent;

const CHUNK_SIZE: usize = 100;
const CHUNK_OVERLAP: usize = 20;
const IGNORE_DIRS: &[&str] = &[
    ".git", "target", "node_modules", ".venv", "venv", "dist", "build",
    ".next", "__pycache__", ".opencode", ".cache", ".config",
];

const TEXT_EXTENSIONS: &[&str] = &[
    "md", "rs", "toml", "py", "js", "ts", "json", "yaml", "yml",
    "html", "css", "scss", "less", "sh", "bash", "txt", "cfg", "ini", "conf",
    "gitignore", "env", "sql", "xml", "java", "rb", "go", "c", "cpp", "h", "hpp",
    "vue", "svelte", "jsx", "tsx", "php", "swift", "kt", "scala", "lua", "zig",
    "r", "ex", "exs", "fish", "zsh", "gradle", "sbt", "dockerfile", "makefile",
    "cmake", "proto", "graphql", "sass", "lock", "patch", "diff",
];

#[derive(Debug, Clone)]
pub struct ChunkInfo {
    pub file_path: String,
    pub content: String,
    pub start_line: usize,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub file_path: String,
    pub content: String,
    pub similarity: f32,
}

fn is_text_file(path: &str) -> bool {
    let p = std::path::Path::new(path);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if TEXT_EXTENSIONS.contains(&ext.as_str()) {
        return true;
    }
    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_lowercase();
        if lower == "dockerfile" || lower == "makefile" {
            return true;
        }
    }
    false
}

fn get_mtime(path: &str) -> f64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .map(|t| t.duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0))
        .unwrap_or(0.0)
}

fn now_iso() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

pub fn walk_workspace(workspace: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut dirs = vec![workspace.to_string()];
    while let Some(dir) = dirs.pop() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') && name != ".env" && name != ".gitignore" {
                    continue;
                }
                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    if !IGNORE_DIRS.contains(&name.as_str()) {
                        dirs.push(path.to_string_lossy().to_string());
                    }
                } else {
                    let ps = path.to_string_lossy().to_string();
                    if is_text_file(&ps) {
                        files.push(ps);
                    }
                }
            }
        }
    }
    files
}

pub fn chunk_file(file_path: &str, content: &str) -> Vec<ChunkInfo> {
    let lines: Vec<&str> = content.lines().collect();
    let mut chunks = Vec::new();

    if lines.len() <= CHUNK_SIZE {
        chunks.push(ChunkInfo {
            file_path: file_path.to_string(),
            content: content.to_string(),
            start_line: 0,
        });
        return chunks;
    }

    let mut start = 0;
    while start < lines.len() {
        let end = std::cmp::min(start + CHUNK_SIZE, lines.len());
        let chunk_content = lines[start..end].join("\n");
        chunks.push(ChunkInfo {
            file_path: file_path.to_string(),
            content: chunk_content,
            start_line: start,
        });
        if end == lines.len() {
            break;
        }
        start = start.saturating_sub(CHUNK_OVERLAP).max(start);
        start += CHUNK_SIZE - CHUNK_OVERLAP;
        if start >= lines.len() {
            break;
        }
    }

    chunks
}

pub async fn embed_text(text: &str, model: &str, ollama_base: &str) -> Result<Vec<f32>, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!("{}/api/embed", ollama_base.trim_end_matches('/'));
    let body = serde_json::json!({
        "model": model,
        "input": text,
        "truncate": true,
    });

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Error al llamar Ollama: {}", e))?;

    let data: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Error al parsear respuesta: {}", e))?;

    let emb = data["embeddings"][0]
        .as_array()
        .ok_or_else(|| "Formato de embedding inesperado: falta embeddings[0]".to_string())?;

    let vec: Vec<f32> = emb
        .iter()
        .filter_map(|v| v.as_f64().map(|f| f as f32))
        .collect();

    if vec.is_empty() {
        return Err("Embedding vacío recibido".to_string());
    }

    Ok(vec)
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum();
    let norm_b: f32 = b.iter().map(|x| x * x).sum();
    dot / (norm_a.sqrt() * norm_b.sqrt() + 1e-10)
}

pub async fn search(
    query: &str,
    model: &str,
    ollama_base: &str,
    top_k: usize,
) -> Result<Vec<SearchResult>, String> {
    let db = db::open_db()?;
    let chunks = db::load_all_chunks(&db)?;
    if chunks.is_empty() {
        return Ok(Vec::new());
    }

    let query_emb = embed_text(query, model, ollama_base).await?;

    let mut scored: Vec<(f32, &db::StoredChunk)> = chunks
        .iter()
        .map(|c| (cosine_similarity(&query_emb, &c.embedding), c))
        .collect();

    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let k = std::cmp::min(top_k, scored.len());
    Ok(scored[..k]
        .iter()
        .map(|(sim, c)| SearchResult {
            file_path: c.file_path.clone(),
            content: c.content.clone(),
            similarity: *sim,
        })
        .collect())
}

pub async fn index_workspace(
    workspace: &str,
    model: &str,
    ollama_base: &str,
    tx: mpsc::UnboundedSender<TuiEvent>,
) {
    let db = match db::open_db() {
        Ok(d) => d,
        Err(e) => {
            let _ = tx.send(TuiEvent::RagDone(Err(e)));
            return;
        }
    };

    let files = walk_workspace(workspace);
    let indexed = db::get_indexed_files(&db).unwrap_or_default();
    let indexed_map: HashMap<String, f64> = indexed.into_iter().collect();
    let mut current_chunks = 0;

    for (i, file_path) in files.iter().enumerate() {
        let mtime = get_mtime(file_path);
        let should_index = match indexed_map.get(file_path) {
            Some(&old_mtime) => (mtime - old_mtime).abs() > 0.001,
            None => true,
        };

        if !should_index {
            if let Ok(count) = db::count_file_chunks(&db, file_path) {
                current_chunks += count;
            }
            continue;
        }

        let _ = db::delete_file_chunks(&db, file_path);

        let content = match std::fs::read_to_string(file_path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let chunks = chunk_file(file_path, &content);

        let _ = tx.send(TuiEvent::RagProgress(format!(
            "RAG: indexando {}/{} ({})",
            i + 1,
            files.len(),
            std::path::Path::new(file_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        )));

        for chunk in &chunks {
            match embed_text(&chunk.content, model, ollama_base).await {
                Ok(embedding) => {
                    let stored = db::StoredChunk {
                        id: 0,
                        file_path: chunk.file_path.clone(),
                        file_mtime: mtime,
                        chunk_index: chunk.start_line as i64,
                        content: chunk.content.clone(),
                        embedding,
                        model: model.to_string(),
                        indexed_at: now_iso(),
                    };
                    if db::insert_chunks(&db, &[stored]).is_ok() {
                        current_chunks += 1;
                    }
                }
                Err(e) => {
                    let _ = tx.send(TuiEvent::RagProgress(format!(
                        "RAG: error embbeding {}: {}",
                        std::path::Path::new(&chunk.file_path)
                            .file_name()
                            .map(|n| n.to_string_lossy())
                            .unwrap_or_default(),
                        e
                    )));
                }
            }
        }
    }

    let current_files: HashSet<String> = files.into_iter().collect();
    for (indexed_file, _) in &indexed_map {
        if !current_files.contains(indexed_file) {
            let _ = db::delete_file_chunks(&db, indexed_file);
        }
    }

    let _ = tx.send(TuiEvent::RagDone(Ok(current_chunks)));
}
