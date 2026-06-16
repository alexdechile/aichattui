use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct CodeBlock {
    pub language: String,
    pub code: String,
    pub suggested_filename: String,
}

pub fn extract_code_blocks(text: &str) -> Vec<CodeBlock> {
    let mut blocks = Vec::new();
    let mut in_block = false;
    let mut language = String::new();
    let mut code = String::new();
    let mut suggested_path = String::new();

    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if in_block {
                let suggested = if !suggested_path.is_empty() {
                    suggested_path.clone()
                } else {
                    suggest_filename(&language, &code)
                };
                blocks.push(CodeBlock {
                    language: language.clone(),
                    code: code.trim().to_string(),
                    suggested_filename: suggested,
                });
                language.clear();
                code.clear();
                suggested_path.clear();
                in_block = false;
            } else {
                in_block = true;
                let rest = line.trim_start()[3..].trim();
                // handle format: ```language:filename or ```language
                if let Some(colon_idx) = rest.find(':') {
                    language = rest[..colon_idx].trim().to_string();
                    suggested_path = rest[colon_idx + 1..].trim().to_string();
                } else {
                    language = rest.to_string();
                }
            }
        } else if in_block {
            code.push_str(line);
            code.push('\n');
        }
    }

    // handle unterminated block
    if in_block && !code.trim().is_empty() {
        let suggested = if !suggested_path.is_empty() {
            suggested_path
        } else {
            suggest_filename(&language, &code)
        };
        blocks.push(CodeBlock {
            language: language.clone(),
            code: code.trim().to_string(),
            suggested_filename: suggested,
        });
    }

    blocks
}

fn is_aichat_config_yaml(code: &str) -> bool {
    let lines: Vec<&str> = code.lines().collect();
    if lines.len() < 3 {
        return false;
    }
    let has_clients = lines.iter().any(|l| l.trim() == "clients:");
    let has_name = lines.iter().any(|l| l.trim().starts_with("- name:"));
    has_clients && has_name
}

fn suggest_filename(language: &str, code: &str) -> String {
    if let Some(first_line) = code.lines().next() {
        let trimmed = first_line.trim();
        for prefix in &["// ", "# ", "; ", "-- ", "/* "] {
            if trimmed.starts_with(prefix) {
                let path_candidate = trimmed[prefix.len()..].trim().trim_end_matches(" */").trim();
                if !path_candidate.is_empty() && (path_candidate.contains('.') || path_candidate.contains('/')) {
                    return path_candidate.to_string();
                }
            }
        }
    }

    if matches!(language.to_lowercase().trim(), "yaml" | "yml") && is_aichat_config_yaml(code) {
        if let Ok(home) = std::env::var("HOME") {
            return std::path::Path::new(&home)
                .join(".config")
                .join("aichat")
                .join("config.yaml")
                .to_string_lossy()
                .to_string();
        }
    }

    let ext = match language.to_lowercase().trim() {
        "rust" | "rs" => "rs",
        "python" | "py" => "py",
        "javascript" | "js" => "js",
        "typescript" | "ts" => "ts",
        "go" => "go",
        "c" => "c",
        "cpp" | "c++" | "cxx" => "cpp",
        "html" => "html",
        "css" => "css",
        "json" => "json",
        "yaml" | "yml" => "yml",
        "toml" => "toml",
        "bash" | "sh" | "shell" => "sh",
        "sql" => "sql",
        "markdown" | "md" => "md",
        "dockerfile" | "docker" => "Dockerfile",
        "makefile" | "make" => "Makefile",
        _ => "txt",
    };
    format!("code.{}", ext)
}

pub struct Utf8StreamDecoder {
    leftover: Vec<u8>,
}

impl Utf8StreamDecoder {
    pub fn new() -> Self {
        Self { leftover: Vec::new() }
    }

    pub fn decode(&mut self, bytes: &[u8]) -> String {
        self.leftover.extend_from_slice(bytes);
        match std::str::from_utf8(&self.leftover) {
            Ok(s) => {
                let result = s.to_string();
                self.leftover.clear();
                result
            }
            Err(e) => {
                let valid_len = e.valid_up_to();
                let result = String::from_utf8_lossy(&self.leftover[..valid_len]).into_owned();
                self.leftover = self.leftover[valid_len..].to_vec();
                result
            }
        }
    }

    pub fn flush(&mut self) -> String {
        let result = String::from_utf8_lossy(&self.leftover).into_owned();
        self.leftover.clear();
        result
    }
}

pub async fn fetch_models() -> Vec<String> {
    let output = Command::new("aichat")
        .arg("--list-models")
        .output()
        .await;
    if let Ok(output) = output {
        let text = String::from_utf8_lossy(&output.stdout);
        let mut models: Vec<String> = text.lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        models.insert(0, "[auto]".to_string());
        models
    } else {
        vec!["[auto]".to_string(), "nvidia:meta/llama-3.1-8b-instruct".to_string()]
    }
}

pub async fn fetch_default_model() -> String {
    let output = Command::new("aichat")
        .arg("--info")
        .output()
        .await;
    if let Ok(output) = output {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if line.starts_with("model ") || line.starts_with("model\t") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    return parts[1].to_string();
                }
            }
        }
    }
    "desconocido".to_string()
}

pub fn suggest_model_for_prompt(prompt: &str, available_models: &[String]) -> Option<String> {
    let prompt_lower = prompt.to_lowercase();

    let code_keywords = [
        "código", "codigo", "code", "function", "función", "bug", "debug",
        "rust", "python", "javascript", "typescript", "programación", "programacion",
        "algoritmo", "api", "implementar", "refactor", "compile", "test", "testing",
        "clase", "class", "struct", "impl", "fn ", "async", "await", "error",
    ];

    let creative_keywords = [
        "escribe", "escribir", "write", "creativo", "creativa", "creative",
        "cuento", "story", "poema", "poem", "idea", "brainstorm",
        "diseño", "design", "arte", "art", "imagina", "imagina", "inventa",
        "historia", "relato", "novela", "ensayo", "texto",
    ];

    let math_keywords = [
        "matemática", "matematica", "math", "álgebra", "algebra", "cálculo", "calculo",
        "ecuación", "ecuacion", "derivada", "integral", "estadística", "estadistica",
        "probabilidad", "teorema", "demostración", "demostracion",
    ];

    let has_code = code_keywords.iter().any(|k| prompt_lower.contains(k));
    let has_creative = creative_keywords.iter().any(|k| prompt_lower.contains(k));
    let has_math = math_keywords.iter().any(|k| prompt_lower.contains(k));

    if has_code {
        let code_models = ["deepseek-coder", "codellama", "codestral", "codegemma", "qwen2.5-coder", "deepseek"];
        for cm in &code_models {
            if let Some(m) = available_models.iter().find(|m| m.to_lowercase().contains(cm)) {
                return Some(m.clone());
            }
        }
    }

    if has_math {
        let math_models = ["qwen", "deepseek", "gemini", "gpt-4o", "claude"];
        for mm in &math_models {
            if let Some(m) = available_models.iter().find(|m| m.to_lowercase().contains(mm)) {
                return Some(m.clone());
            }
        }
    }

    if has_creative {
        let creative_models = ["gpt-4o", "claude", "gemini", "llama", "mistral"];
        for cm in &creative_models {
            if let Some(m) = available_models.iter().find(|m| m.to_lowercase().contains(cm)) {
                return Some(m.clone());
            }
        }
    }

    None
}

pub fn build_aichat_args(
    query: &str,
    model: &str,
    session_name: &str,
    code_only: bool,
    execute_mode: bool,
    system_prompt: &str,
) -> Vec<String> {
    let mut args = vec![
        "-s".to_string(),
        session_name.to_string(),
    ];

    if !system_prompt.is_empty() {
        args.push("--prompt".to_string());
        args.push(system_prompt.to_string());
    }

    if model != "[auto]" {
        args.push("-m".to_string());
        args.push(model.to_string());
    }

    args.push("--save-session".to_string());

    if code_only {
        args.push("-c".to_string());
    }
    if execute_mode {
        args.push("-e".to_string());
    }

    args.push(query.to_string());
    args
}

pub async fn generate_image(
    prompt: &str,
    api_key: &str,
    output_path: &str,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;

    let body = serde_json::json!({
        "model": "black-forest-labs/FLUX-1-schnell",
        "prompt": prompt,
        "width": 1024,
        "height": 1024,
    });

    let resp = client
        .post("https://api.deepinfra.com/v1/openai/images/generations")
        .header("Authorization", format!("Bearer {}", api_key))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Error al generar imagen: {}", e))?;

    let data: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Error al leer respuesta: {}", e))?;

    let url = data["data"][0]["url"]
        .as_str()
        .ok_or_else(|| "No se recibió URL de imagen".to_string())?
        .to_string();

    // Descargar la imagen
    let img_data = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Error al descargar imagen: {}", e))?
        .bytes()
        .await
        .map_err(|e| format!("Error al leer imagen: {}", e))?;

    // Asegurar que el directorio existe
    if let Some(parent) = std::path::Path::new(output_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    tokio::fs::write(output_path, &img_data)
        .await
        .map_err(|e| format!("Error al guardar imagen: {}", e))?;

    Ok(output_path.to_string())
}

pub async fn compress_session(model: &str, session_name: &str) -> Result<String, String> {
    let output = Command::new("aichat")
        .arg("-s")
        .arg(session_name)
        .arg("-m")
        .arg(model)
        .arg("-S")
        .arg("Resume la conversación anterior de forma ultra-concisa manteniendo sólo los hechos clave para continuar el diálogo, en español. Sé extremadamente breve y conciso (máximo 80 palabras).")
        .output()
        .await
        .map_err(|e| e.to_string())?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_code_blocks_simple() {
        let input = "```rust\nfn main() {}\n```";
        let blocks = extract_code_blocks(input);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].language, "rust");
        assert_eq!(blocks[0].code.trim(), "fn main() {}");
    }

    #[test]
    fn test_extract_code_blocks_with_filename() {
        let input = "```rust:src/main.rs\nfn main() {}```";
        let blocks = extract_code_blocks(input);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].suggested_filename, "src/main.rs");
    }

    #[test]
    fn test_extract_code_blocks_multiple() {
        let input = "```py\nx=1\n```\n```js\ny=2\n```";
        let blocks = extract_code_blocks(input);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].language, "py");
        assert_eq!(blocks[1].language, "js");
    }

    #[test]
    fn test_extract_code_blocks_unterminated() {
        let input = "```python\nprint(1)\n";
        let blocks = extract_code_blocks(input);
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].code.contains("print"));
    }

    #[test]
    fn test_suggest_filename_via_comment() {
        let input = "```rust\n// src/lib.rs\nfn main() {}\n```";
        let blocks = extract_code_blocks(input);
        assert_eq!(blocks[0].suggested_filename, "src/lib.rs");
    }

    #[test]
    fn test_suggest_filename_by_language() {
        let input = "```python\nprint('hello')```";
        let blocks = extract_code_blocks(input);
        assert_eq!(blocks[0].suggested_filename, "code.py");
    }

    #[test]
    fn test_utf8_decoder_normal() {
        let mut d = Utf8StreamDecoder::new();
        assert_eq!(d.decode(b"hello"), "hello");
        assert_eq!(d.flush(), "");
    }

    #[test]
    fn test_utf8_decoder_multi_byte_split() {
        let mut d = Utf8StreamDecoder::new();
        // "ñ" is 2 bytes in UTF-8: 0xC3 0xB1
        assert_eq!(d.decode(b"ab"), "ab");
        // partial multi-byte
        assert_eq!(d.decode(b"\xC3"), "");
        assert_eq!(d.decode(b"\xB1"), "ñ");
        assert_eq!(d.flush(), "");
    }

    #[test]
    fn test_utf8_decoder_flush_leftover() {
        let mut d = Utf8StreamDecoder::new();
        assert_eq!(d.decode(b"\xC3"), "");
        assert_eq!(d.flush(), "\u{FFFD}");
    }

    #[test]
    fn test_build_aichat_args_default() {
        let args = build_aichat_args("hello", "gpt-4o", "sess1", false, false, "");
        assert!(args.contains(&"-s".to_string()));
        assert!(args.contains(&"sess1".to_string()));
        assert!(args.contains(&"-m".to_string()));
        assert!(args.contains(&"gpt-4o".to_string()));
        assert!(args.contains(&"--save-session".to_string()));
        assert!(args.contains(&"hello".to_string()));
        assert!(!args.contains(&"-c".to_string()));
        assert!(!args.contains(&"-e".to_string()));
    }

    #[test]
    fn test_build_aichat_args_code_exec() {
        let args = build_aichat_args("test", "[auto]", "s", true, true, "prompt");
        assert!(args.contains(&"-c".to_string()));
        assert!(args.contains(&"-e".to_string()));
        assert!(args.contains(&"--prompt".to_string()));
        assert!(args.contains(&"prompt".to_string()));
        assert!(!args.contains(&"-m".to_string()));
    }

    #[test]
    fn test_suggest_model_for_prompt_code() {
        let models = vec!["deepseek-coder".to_string(), "gpt-4o".to_string()];
        let sug = suggest_model_for_prompt("necesito código en rust", &models);
        assert_eq!(sug, Some("deepseek-coder".to_string()));
    }

    #[test]
    fn test_suggest_model_for_prompt_creative() {
        let models = vec!["deepseek-coder".to_string(), "gpt-4o".to_string()];
        let sug = suggest_model_for_prompt("escribe un cuento", &models);
        assert_eq!(sug, Some("gpt-4o".to_string()));
    }

    #[test]
    fn test_suggest_model_for_prompt_none() {
        let models = vec!["deepseek-coder".to_string()];
        let sug = suggest_model_for_prompt("hola mundo", &models);
        assert_eq!(sug, None);
    }
}
