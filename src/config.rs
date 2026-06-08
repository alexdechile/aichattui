use crate::state::ProviderEntry;

fn get_config_path() -> std::path::PathBuf {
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
