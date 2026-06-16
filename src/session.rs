use crate::state::SessionFile;

pub fn get_sessions_dir() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/alexdechile".to_string());
    std::path::PathBuf::from(home)
        .join(".config")
        .join("aichat")
        .join("sessions")
}

pub fn get_session_path(session_name: &str) -> std::path::PathBuf {
    get_sessions_dir().join(format!("{}.yaml", session_name))
}

fn try_repair_yaml(content: &str) -> Option<SessionFile> {
    let lines: Vec<&str> = content.lines().collect();

    // Find line positions where messages start
    let msg_indices: Vec<usize> = lines.iter()
        .enumerate()
        .filter(|(_, l)| l.trim_start().starts_with("- role:"))
        .map(|(i, _)| i)
        .collect();

    // Try parsing without each trailing message, most aggressive first
    for keep_count in (0..=msg_indices.len()).rev() {
        let end = if keep_count == 0 {
            // No messages — find "messages:" line
            match lines.iter().position(|l| {
                let t = l.trim();
                t == "messages:" || t.starts_with("messages:")
            }) {
                Some(pos) => pos,
                None if msg_indices.is_empty() => lines.len(),
                None => continue,
            }
        } else {
            msg_indices[keep_count - 1]
        };

        let partial = lines[..end].join("\n");
        if let Ok(s) = serde_yaml::from_str::<SessionFile>(&partial) {
            return Some(s);
        }
    }

    // Fallback: extract model and mode only
    let model = content.lines()
        .find_map(|l| l.strip_prefix("model:").map(|v| v.trim().trim_matches('"').to_string()))
        .filter(|v| !v.is_empty());
    let mode = content.lines()
        .find_map(|l| l.strip_prefix("mode:").map(|v| v.trim().trim_matches('"').to_string()))
        .filter(|v| !v.is_empty());

    Some(SessionFile { model, mode, messages: Vec::new() })
}

pub fn load_session(session_name: &str) -> SessionFile {
    let path = get_session_path(session_name);
    if path.exists() {
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Ok(session) = serde_yaml::from_str::<SessionFile>(&content) {
                return session;
            }
            if let Some(recovered) = try_repair_yaml(&content) {
                return recovered;
            }
        }
    }
    SessionFile {
        model: None,
        mode: None,
        messages: Vec::new(),
    }
}

pub fn save_session(session_name: &str, session: &SessionFile) -> Result<(), String> {
    let path = get_session_path(session_name);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let content = serde_yaml::to_string(session)
        .map_err(|e| format!("Failed to serialize session: {}", e))?;
    std::fs::write(&path, content)
        .map_err(|e| format!("Failed to write session: {}", e))?;
    Ok(())
}

pub fn list_sessions() -> Vec<(String, Option<String>)> {
    let dir = get_sessions_dir();
    let mut sessions = Vec::new();
    if dir.exists() {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map_or(false, |e| e == "yaml") {
                    if let Some(stem) = path.file_stem() {
                        let name = stem.to_string_lossy().to_string();
                        let mode = load_session(&name).mode;
                        sessions.push((name, mode));
                    }
                }
            }
        }
    }
    sessions.sort_by(|a, b| a.0.cmp(&b.0));
    sessions
}

pub fn delete_session(session_name: &str) -> Result<(), String> {
    let path = get_session_path(session_name);
    if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|e| format!("Error al borrar sesión: {}", e))
    } else {
        Err(format!("Sesión '{}' no encontrada", session_name))
    }
}

pub fn repair_session(session_name: &str) -> Result<(), String> {
    let path = get_session_path(session_name);
    if !path.exists() {
        return Err(format!("Sesión '{}' no encontrada", session_name));
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("Error al leer sesión: {}", e))?;

    let repaired = try_repair_yaml(&content)
        .unwrap_or_else(|| SessionFile { model: None, mode: None, messages: Vec::new() });

    let serialized = serde_yaml::to_string(&repaired)
        .map_err(|e| format!("Error al serializar sesión recuperada: {}", e))?;
    std::fs::write(&path, serialized)
        .map_err(|e| format!("Error al escribir sesión recuperada: {}", e))?;
    Ok(())
}
