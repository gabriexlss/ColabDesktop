use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const SERVICE_NAME: &str = "colab-desktop";
const KEY_TAILSCALE: &str = "tailscale_authkey";
const KEY_HF_TOKEN: &str = "hf_token";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FallbackSecrets {
    tailscale_authkey: Option<String>,
    hf_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SecretSnapshot {
    pub value: Option<String>,
    pub backend: String,
}

pub struct SecretStore {
    fallback_path: PathBuf,
}

impl SecretStore {
    pub fn new(config_dir: &Path) -> Self {
        Self {
            fallback_path: config_dir.join("secrets.json"),
        }
    }

    pub fn get_tailscale_key(&self) -> SecretSnapshot {
        self.get_secret(KEY_TAILSCALE)
    }

    pub fn get_hf_token(&self) -> SecretSnapshot {
        self.get_secret(KEY_HF_TOKEN)
    }

    pub fn set_tailscale_key(&self, value: &str) -> Result<String, String> {
        self.set_secret(KEY_TAILSCALE, value)
    }

    pub fn set_hf_token(&self, value: &str) -> Result<String, String> {
        self.set_secret(KEY_HF_TOKEN, value)
    }

    pub fn clear_tailscale_key(&self) -> Result<(), String> {
        self.delete_secret(KEY_TAILSCALE)
    }

    pub fn clear_hf_token(&self) -> Result<(), String> {
        self.delete_secret(KEY_HF_TOKEN)
    }

    pub fn active_backend_label(&self) -> String {
        match keyring::Entry::new(SERVICE_NAME, "__probe__") {
            Ok(entry) => match entry.get_password() {
                Ok(_) | Err(keyring::Error::NoEntry) => {
                    if self.fallback_path.exists() {
                        "local_file_0600".to_string()
                    } else {
                        "keyring".to_string()
                    }
                }
                Err(_) => "local_file_0600".to_string(),
            },
            Err(_) => "local_file_0600".to_string(),
        }
    }

    fn get_secret(&self, key: &str) -> SecretSnapshot {
        if let Ok(entry) = keyring::Entry::new(SERVICE_NAME, key) {
            match entry.get_password() {
                Ok(val) if !val.trim().is_empty() => {
                    return SecretSnapshot {
                        value: Some(val),
                        backend: "keyring".to_string(),
                    };
                }
                Ok(_) | Err(keyring::Error::NoEntry) => {
                    // Check local fallback in case OS keyring wasn't available when saved.
                    if let Some(val) = self.read_fallback_map().get(key).cloned() {
                        if !val.trim().is_empty() {
                            return SecretSnapshot {
                                value: Some(val),
                                backend: "local_file_0600".to_string(),
                            };
                        }
                    }
                    return SecretSnapshot {
                        value: None,
                        backend: "keyring".to_string(),
                    };
                }
                Err(_) => {
                    // Keyring daemon unavailable or locked; fall through to local file.
                }
            }
        }

        let val = self
            .read_fallback_map()
            .get(key)
            .cloned()
            .filter(|v| !v.trim().is_empty());
        SecretSnapshot {
            value: val,
            backend: "local_file_0600".to_string(),
        }
    }

    fn set_secret(&self, key: &str, value: &str) -> Result<String, String> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            self.delete_secret(key)?;
            return Ok(self.active_backend_label());
        }

        if let Ok(entry) = keyring::Entry::new(SERVICE_NAME, key) {
            if entry.set_password(trimmed).is_ok() {
                // Keep fallback clean if secret migrated to OS keyring.
                let _ = self.delete_fallback_key(key);
                return Ok("keyring".to_string());
            }
        }

        self.write_fallback_key(key, Some(trimmed.to_string()))?;
        Ok("local_file_0600".to_string())
    }

    fn delete_secret(&self, key: &str) -> Result<(), String> {
        if let Ok(entry) = keyring::Entry::new(SERVICE_NAME, key) {
            let _ = entry.delete_credential();
        }
        self.delete_fallback_key(key)
    }

    fn read_fallback_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        let Ok(raw) = fs::read_to_string(&self.fallback_path) else {
            return map;
        };
        let Ok(parsed) = serde_json::from_str::<FallbackSecrets>(&raw) else {
            return map;
        };
        if let Some(v) = parsed.tailscale_authkey {
            map.insert(KEY_TAILSCALE.to_string(), v);
        }
        if let Some(v) = parsed.hf_token {
            map.insert(KEY_HF_TOKEN.to_string(), v);
        }
        map
    }

    fn write_fallback_key(&self, key: &str, value: Option<String>) -> Result<(), String> {
        let mut current = if let Ok(raw) = fs::read_to_string(&self.fallback_path) {
            serde_json::from_str::<FallbackSecrets>(&raw).unwrap_or_default()
        } else {
            FallbackSecrets::default()
        };

        match key {
            KEY_TAILSCALE => current.tailscale_authkey = value,
            KEY_HF_TOKEN => current.hf_token = value,
            _ => return Err(format!("Chave secreta desconhecida: {key}")),
        }

        if let Some(parent) = self.fallback_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Falha ao criar diretório de configuração: {e}"))?;
        }

        let json = serde_json::to_string_pretty(&current)
            .map_err(|e| format!("Falha ao serializar segredos: {e}"))?;
        write_private_file(&self.fallback_path, json.as_bytes())
    }

    fn delete_fallback_key(&self, key: &str) -> Result<(), String> {
        if !self.fallback_path.exists() {
            return Ok(());
        }
        let mut current = if let Ok(raw) = fs::read_to_string(&self.fallback_path) {
            serde_json::from_str::<FallbackSecrets>(&raw).unwrap_or_default()
        } else {
            FallbackSecrets::default()
        };

        match key {
            KEY_TAILSCALE => current.tailscale_authkey = None,
            KEY_HF_TOKEN => current.hf_token = None,
            _ => {}
        }

        if current.tailscale_authkey.is_none() && current.hf_token.is_none() {
            let _ = fs::remove_file(&self.fallback_path);
            return Ok(());
        }

        let json = serde_json::to_string_pretty(&current)
            .map_err(|e| format!("Falha ao atualizar secrets.json: {e}"))?;
        write_private_file(&self.fallback_path, json.as_bytes())
    }
}

pub fn mask_secret(secret: &str) -> String {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    if trimmed.starts_with("tskey-auth-") {
        format!("tskey-auth-••••{tail}")
    } else if trimmed.starts_with("hf_") {
        format!("hf_••••{tail}")
    } else {
        let head: String = chars[..4].iter().collect();
        format!("{head}••••{tail}")
    }
}

fn write_private_file(path: &Path, content: &[u8]) -> Result<(), String> {
    fs::write(path, content).map_err(|e| format!("Falha ao gravar arquivo local: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o600);
        fs::set_permissions(path, perms)
            .map_err(|e| format!("Falha ao aplicar permissão 0600 em segredos: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_tailscale_and_hf_tokens_safely() {
        assert_eq!(
            mask_secret("tskey-auth-k9x2918a-CNTRL7732"),
            "tskey-auth-••••7732"
        );
        assert_eq!(mask_secret("hf_x9Km2pL8qR4vT7wZ"), "hf_••••T7wZ");
        assert_eq!(mask_secret("short"), "••••••••");
    }

    #[test]
    fn fallback_file_roundtrip_and_cleanup() {
        let dir = std::env::temp_dir().join(format!("colab_desktop_sec_{}", uuid::Uuid::new_v4()));
        let store = SecretStore::new(&dir);
        store
            .write_fallback_key(KEY_TAILSCALE, Some("tskey-auth-test-1234".to_string()))
            .unwrap();
        assert_eq!(
            store
                .read_fallback_map()
                .get(KEY_TAILSCALE)
                .map(String::as_str),
            Some("tskey-auth-test-1234")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&store.fallback_path)
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        store.delete_fallback_key(KEY_TAILSCALE).unwrap();
        assert!(!store.fallback_path.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
