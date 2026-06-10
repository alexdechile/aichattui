use rusqlite::{params, Connection};

#[derive(Debug, Clone)]
pub struct StoredChunk {
    #[allow(dead_code)]
    pub id: i64,
    pub file_path: String,
    pub file_mtime: f64,
    pub chunk_index: i64,
    pub content: String,
    pub embedding: Vec<f32>,
    pub model: String,
    pub indexed_at: String,
}

fn db_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/alexdechile".to_string());
    std::path::PathBuf::from(&home).join(".config").join("aichattui").join("rag.db")
}

pub fn open_db() -> Result<Connection, String> {
    let path = db_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let conn = Connection::open(&path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS chunks (
            id INTEGER PRIMARY KEY,
            file_path TEXT NOT NULL,
            file_mtime REAL NOT NULL,
            chunk_index INTEGER NOT NULL,
            content TEXT NOT NULL,
            embedding BLOB,
            model TEXT NOT NULL,
            indexed_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_chunks_file ON chunks(file_path);"
    ).map_err(|e| e.to_string())?;
    Ok(conn)
}

pub fn count_chunks(conn: &Connection) -> Result<usize, String> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM chunks", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    Ok(count as usize)
}

pub fn get_indexed_files(conn: &Connection) -> Result<Vec<(String, f64)>, String> {
    let mut stmt = conn.prepare("SELECT DISTINCT file_path, file_mtime FROM chunks")
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
    }).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for row in rows {
        files.push(row.map_err(|e| e.to_string())?);
    }
    Ok(files)
}

pub fn count_file_chunks(conn: &Connection, file_path: &str) -> Result<usize, String> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM chunks WHERE file_path = ?1",
        params![file_path],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    Ok(count as usize)
}

pub fn delete_file_chunks(conn: &Connection, file_path: &str) -> Result<(), String> {
    conn.execute("DELETE FROM chunks WHERE file_path = ?1", params![file_path])
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn embedding_to_blob(emb: &[f32]) -> Vec<u8> {
    unsafe {
        std::slice::from_raw_parts(emb.as_ptr() as *const u8, emb.len() * 4).to_vec()
    }
}

fn blob_to_embedding(blob: &[u8]) -> Vec<f32> {
    unsafe {
        std::slice::from_raw_parts(blob.as_ptr() as *const f32, blob.len() / 4).to_vec()
    }
}

pub fn insert_chunks(conn: &Connection, chunks: &[StoredChunk]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    for chunk in chunks {
        let emb_bytes = embedding_to_blob(&chunk.embedding);
        tx.execute(
            "INSERT INTO chunks (file_path, file_mtime, chunk_index, content, embedding, model, indexed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                chunk.file_path,
                chunk.file_mtime,
                chunk.chunk_index,
                chunk.content,
                emb_bytes,
                chunk.model,
                chunk.indexed_at,
            ],
        ).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

pub fn load_all_chunks(conn: &Connection) -> Result<Vec<StoredChunk>, String> {
    let mut stmt = conn.prepare(
        "SELECT id, file_path, file_mtime, chunk_index, content, embedding, model, indexed_at FROM chunks"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| {
        let emb_blob: Vec<u8> = row.get::<_, Vec<u8>>(5)?;
        let embedding = blob_to_embedding(&emb_blob);
        Ok(StoredChunk {
            id: row.get(0)?,
            file_path: row.get(1)?,
            file_mtime: row.get(2)?,
            chunk_index: row.get(3)?,
            content: row.get(4)?,
            embedding,
            model: row.get(6)?,
            indexed_at: row.get(7)?,
        })
    }).map_err(|e| e.to_string())?;
    let mut chunks = Vec::new();
    for row in rows {
        chunks.push(row.map_err(|e| e.to_string())?);
    }
    Ok(chunks)
}
