use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{AppSettings, EngineType, GpuType, KvCacheType, ModelPreset};

pub struct ConfigStore {
    settings_path: PathBuf,
    presets_path: PathBuf,
}

impl ConfigStore {
    pub fn new(config_dir: &Path) -> Self {
        Self {
            settings_path: config_dir.join("settings.json"),
            presets_path: config_dir.join("presets.json"),
        }
    }

    pub fn load_settings(&self) -> AppSettings {
        let Ok(raw) = fs::read_to_string(&self.settings_path) else {
            return AppSettings::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        if let Some(parent) = self.settings_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Falha ao criar diretório de configuração: {e}"))?;
        }
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| format!("Falha ao serializar configurações: {e}"))?;
        fs::write(&self.settings_path, json)
            .map_err(|e| format!("Falha ao salvar settings.json: {e}"))
    }

    pub fn load_presets(&self) -> Vec<ModelPreset> {
        let Ok(raw) = fs::read_to_string(&self.presets_path) else {
            return default_presets();
        };
        match serde_json::from_str::<Vec<ModelPreset>>(&raw) {
            Ok(list) if !list.is_empty() => list,
            _ => default_presets(),
        }
    }

    pub fn save_presets(&self, presets: &[ModelPreset]) -> Result<(), String> {
        if let Some(parent) = self.presets_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Falha ao criar diretório de configuração: {e}"))?;
        }
        let json = serde_json::to_string_pretty(presets)
            .map_err(|e| format!("Falha ao serializar presets: {e}"))?;
        fs::write(&self.presets_path, json)
            .map_err(|e| format!("Falha ao salvar presets.json: {e}"))
    }
}

pub fn resolve_app_config_dir() -> PathBuf {
    if let Some(base) = dirs::config_dir() {
        base.join("colab-desktop")
    } else {
        PathBuf::from(".colab-desktop")
    }
}

pub fn default_presets() -> Vec<ModelPreset> {
    vec![
        ModelPreset {
            id: "qwen4-35b-a3b-q8".to_string(),
            name: "Qwen4-35B-A3B Q8_0".to_string(),
            gpu: GpuType::A100_40,
            engine: EngineType::LlamaServer,
            model_id: "AtomicChat/Qwen4-35B-A3B-Uncensored-GGUF:Q8_0".to_string(),
            ctx_size: 32768,
            kv_cache_type: KvCacheType::Q8_0,
            lora_url: String::new(),
            port: 8080,
            note: "Excelente velocidade MoE em A100 40GB/80GB".to_string(),
        },
        ModelPreset {
            id: "qwen38-27b-q8".to_string(),
            name: "Qwen3.8-27B Q8_0".to_string(),
            gpu: GpuType::A100_40,
            engine: EngineType::LlamaServer,
            model_id: "Qwen/Qwen3.8-27B-Instruct-GGUF:Q8_0".to_string(),
            ctx_size: 32768,
            kv_cache_type: KvCacheType::Q8_0,
            lora_url: String::new(),
            port: 8080,
            note: "Modelo denso equilibrado para A100 40GB".to_string(),
        },
        ModelPreset {
            id: "gemma-4-31b-fp8".to_string(),
            name: "Gemma 4 31B FP8".to_string(),
            gpu: GpuType::G4,
            engine: EngineType::Vllm,
            model_id: "google/gemma-4-31b-it-FP8".to_string(),
            ctx_size: 32768,
            kv_cache_type: KvCacheType::F16,
            lora_url: String::new(),
            port: 8080,
            note: "Safetensors FP8 nativo via vLLM (ideal para G4 Blackwell 96GB)".to_string(),
        },
        ModelPreset {
            id: "qwen3-coder-next-80b-q6k".to_string(),
            name: "Qwen3-Coder-Next-80B Q6_K".to_string(),
            gpu: GpuType::A100_80,
            engine: EngineType::LlamaServer,
            model_id: "unsloth/Qwen3-Coder-Next-80B-GGUF:Q6_K".to_string(),
            ctx_size: 32768,
            kv_cache_type: KvCacheType::Q8_0,
            lora_url: String::new(),
            port: 8080,
            note: "Foco em código — requer A100 80GB ou G4 96GB".to_string(),
        },
        ModelPreset {
            id: "hermes-4-70b-q6k".to_string(),
            name: "Hermes-4-70B Q6_K".to_string(),
            gpu: GpuType::A100_80,
            engine: EngineType::LlamaServer,
            model_id: "NousResearch/Hermes-4-70B-GGUF:Q6_K".to_string(),
            ctx_size: 32768,
            kv_cache_type: KvCacheType::Q8_0,
            lora_url: String::new(),
            port: 8080,
            note: "70B sem censura — requer A100 80GB ou G4 96GB".to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_presets_include_all_five_requested_models() {
        let presets = default_presets();
        assert_eq!(presets.len(), 5);
        assert!(presets.iter().any(|p| p.name.contains("Qwen4-35B-A3B")));
        assert!(presets.iter().any(|p| p.name.contains("Qwen3.8-27B")));
        assert!(presets.iter().any(|p| p.name.contains("Gemma 4 31B FP8")));
        assert!(presets
            .iter()
            .any(|p| p.name.contains("Qwen3-Coder-Next-80B")));
        assert!(presets.iter().any(|p| p.name.contains("Hermes-4-70B")));
    }

    #[test]
    fn config_store_roundtrip() {
        let dir = std::env::temp_dir().join(format!("colab_desktop_cfg_{}", uuid::Uuid::new_v4()));
        let store = ConfigStore::new(&dir);
        let settings = AppSettings {
            colab_binary_path: "~/.local/bin/colab".to_string(),
            wsl_distro: "Ubuntu-24.04".to_string(),
            default_session_name: "gpu-main".to_string(),
        };
        store.save_settings(&settings).unwrap();
        let loaded = store.load_settings();
        assert_eq!(loaded.colab_binary_path, "~/.local/bin/colab");
        assert_eq!(loaded.wsl_distro, "Ubuntu-24.04");
        assert_eq!(loaded.default_session_name, "gpu-main");
        let _ = fs::remove_dir_all(&dir);
    }
}
