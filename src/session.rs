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

pub fn load_session(session_name: &str) -> SessionFile {
    let path = get_session_path(session_name);
    if path.exists() {
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Ok(session) = serde_yaml::from_str::<SessionFile>(&content) {
                return session;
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
