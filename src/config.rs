use crate::state::ProviderEntry;

pub fn get_config_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/alexdechile".to_string());
    std::path::PathBuf::from(home).join(".config").join("aichat").join("config.yaml")
}

pub fn read_providers() -> Vec<ProviderEntry> {
    let path = get_config_path();
    if !path.exists() {
        return Vec::new();
    }
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let value: serde_yaml::Value = match serde_yaml::from_str(&content) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let mut providers = Vec::new();
    if let Some(clients) = value.get("clients").and_then(|c| c.as_sequence()) {
        for client in clients {
            let type_name = client.get("type").and_then(|t| t.as_str()).unwrap_or("?").to_string();
            let name = client.get("name").and_then(|t| t.as_str()).unwrap_or("?").to_string();
            let api_base = client.get("api_base").and_then(|t| t.as_str()).unwrap_or("").to_string();
            let models: Vec<String> = client
                .get("models")
                .and_then(|m| m.as_sequence())
                .map(|seq| {
                    seq.iter()
                        .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            providers.push(ProviderEntry { type_name, name, api_base, models });
        }
    }
    providers
}

pub fn add_provider(
    type_name: &str,
    name: &str,
    api_base: &str,
    api_key: &str,
    models_str: &str,
) -> Result<(), String> {
    let path = get_config_path();
    let content = std::fs::read_to_string(&path).unwrap_or_default();
    let mut value: serde_yaml::Value = serde_yaml::from_str(&content).unwrap_or(serde_yaml::Value::Mapping(serde_yaml::Mapping::new()));

    let models_list: Vec<serde_yaml::Value> = models_str
        .split(',')
        .map(|m| {
            let mut map = serde_yaml::Mapping::new();
            map.insert(
                serde_yaml::Value::String("name".to_string()),
                serde_yaml::Value::String(m.trim().to_string()),
            );
            serde_yaml::Value::Mapping(map)
        })
        .collect();

    let mut client = serde_yaml::Mapping::new();
    client.insert(
        serde_yaml::Value::String("type".to_string()),
        serde_yaml::Value::String(type_name.to_string()),
    );
    client.insert(
        serde_yaml::Value::String("name".to_string()),
        serde_yaml::Value::String(name.to_string()),
    );
    client.insert(
        serde_yaml::Value::String("api_base".to_string()),
        serde_yaml::Value::String(api_base.to_string()),
    );
    client.insert(
        serde_yaml::Value::String("api_key".to_string()),
        serde_yaml::Value::String(api_key.to_string()),
    );
    client.insert(
        serde_yaml::Value::String("models".to_string()),
        serde_yaml::Value::Sequence(models_list),
    );

    let clients = value
        .get_mut("clients")
        .and_then(|c| c.as_sequence_mut());

    if let Some(clients) = clients {
        clients.push(serde_yaml::Value::Mapping(client));
    } else {
        value.as_mapping_mut().unwrap().insert(
            serde_yaml::Value::String("clients".to_string()),
            serde_yaml::Value::Sequence(vec![serde_yaml::Value::Mapping(client)]),
        );
    }

    let out = serde_yaml::to_string(&value)
        .map_err(|e| format!("Serialization error: {}", e))?;
    std::fs::write(&path, out)
        .map_err(|e| format!("Write error: {}", e))?;
    Ok(())
}

pub fn get_ollama_base() -> Option<String> {
    let providers = read_providers();
    providers.iter()
        .find(|p| p.name == "ollama" || p.api_base.contains("11434"))
        .map(|p| {
            let base = p.api_base.trim_end_matches('/').to_string();
            if base.ends_with("/v1") {
                base[..base.len() - 3].trim_end_matches('/').to_string()
            } else {
                base
            }
        })
}

pub fn get_embedding_model() -> Option<String> {
    let providers = read_providers();
    for p in &providers {
        if p.name == "ollama" || p.api_base.contains("11434") {
            // Check models with type: embedding
            for m in &p.models {
                if m.contains("embed") {
                    return Some(m.clone());
                }
            }
        }
    }
    None
}

#[allow(dead_code)]
pub fn update_provider_models(name: &str, new_models: &[String]) -> Result<usize, String> {
    let path = get_config_path();
    let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut value: serde_yaml::Value = serde_yaml::from_str(&content).map_err(|e| e.to_string())?;

    if let Some(clients) = value.get_mut("clients").and_then(|c| c.as_sequence_mut()) {
        for client in clients {
            if client.get("name").and_then(|n| n.as_str()) == Some(name) {
                let models: Vec<serde_yaml::Value> = new_models.iter()
                    .map(|m| {
                        let mut map = serde_yaml::Mapping::new();
                        map.insert(
                            serde_yaml::Value::String("name".to_string()),
                            serde_yaml::Value::String(m.clone()),
                        );
                        serde_yaml::Value::Mapping(map)
                    })
                    .collect();
                client.as_mapping_mut().ok_or_else(|| "No es un mapping".to_string())?.insert(
                    serde_yaml::Value::String("models".to_string()),
                    serde_yaml::Value::Sequence(models),
                );

                let out = serde_yaml::to_string(&value).map_err(|e| e.to_string())?;
                std::fs::write(&path, out).map_err(|e| e.to_string())?;
                return Ok(new_models.len());
            }
        }
    }
    Err(format!("Provider '{}' no encontrado en config.yaml", name))
}

pub fn get_deepinfra_api_key() -> Option<String> {
    let path = get_config_path();
    let content = std::fs::read_to_string(&path).ok()?;
    let value: serde_yaml::Value = serde_yaml::from_str(&content).ok()?;
    let clients = value.get("clients")?.as_sequence()?;
    for client in clients {
        if client.get("name")?.as_str()? == "deepinfra" {
            return client.get("api_key")?.as_str().map(|s| s.to_string());
        }
    }
    None
}

pub fn sync_ollama_models() -> Result<usize, String> {
    let providers = read_providers();
    let ollama_provider = providers.iter().find(|p| p.name == "ollama" || p.api_base.contains("11434"));

    if let Some(p) = ollama_provider {
        let url = if p.api_base.ends_with("/v1") {
            p.api_base.replace("/v1", "/api/tags")
        } else {
            format!("{}/api/tags", p.api_base.trim_end_matches('/'))
        };

        let output = std::process::Command::new("curl")
            .arg("-s")
            .arg(&url)
            .output()
            .map_err(|e| format!("Error ejecutando curl: {}", e))?;

        if !output.status.success() {
            return Err("Error al conectar con la API de Ollama".to_string());
        }

        let json: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("Error parseando JSON de Ollama: {}", e))?;

        let new_models: Vec<String> = json["models"]
            .as_array()
            .ok_or("Formato JSON de Ollama inválido")?
            .iter()
            .filter_map(|m| m["name"].as_str().map(|s| s.to_string()))
            .collect();

        if new_models.is_empty() {
            return Err("No se encontraron modelos en Ollama".to_string());
        }

        let path = get_config_path();
        let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut value: serde_yaml::Value = serde_yaml::from_str(&content).map_err(|e| e.to_string())?;

        if let Some(clients) = value.get_mut("clients").and_then(|c| c.as_sequence_mut()) {
            for client in clients {
                if client.get("name").and_then(|n| n.as_str()) == Some(&p.name) {
                    let mut models_list = Vec::new();
                    for m_name in &new_models {
                        let mut map = serde_yaml::Mapping::new();
                        map.insert(
                            serde_yaml::Value::String("name".to_string()),
                            serde_yaml::Value::String(m_name.clone()),
                        );
                        if m_name.contains("embed") {
                            map.insert(
                                serde_yaml::Value::String("type".to_string()),
                                serde_yaml::Value::String("embedding".to_string()),
                            );
                        } else {
                            map.insert(
                                serde_yaml::Value::String("supports_tools".to_string()),
                                serde_yaml::Value::Bool(true),
                            );
                        }
                        models_list.push(serde_yaml::Value::Mapping(map));
                    }
                    client.as_mapping_mut().unwrap().insert(
                        serde_yaml::Value::String("models".to_string()),
                        serde_yaml::Value::Sequence(models_list),
                    );
                    break;
                }
            }
        }

        let out = serde_yaml::to_string(&value).map_err(|e| e.to_string())?;
        std::fs::write(&path, out).map_err(|e| e.to_string())?;

        Ok(new_models.len())
    } else {
        Err("No se encontró el provider de Ollama en config.yaml".to_string())
    }
}
