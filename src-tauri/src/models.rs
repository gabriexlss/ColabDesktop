use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuType {
    T4,
    L4,
    A100_40,
    A100_80,
    G4,
}

impl GpuType {
    /// Returns the exact flags to pass to `colab new -s <NAME> ...`.
    /// Note: `G4` and `L4` are single-shape runtimes and must NOT receive `--high-mem`.
    pub fn colab_cli_args(self) -> Vec<&'static str> {
        match self {
            GpuType::T4 => vec!["--gpu", "T4"],
            GpuType::L4 => vec!["--gpu", "L4"],
            GpuType::A100_40 => vec!["--gpu", "A100"],
            GpuType::A100_80 => vec!["--gpu", "A100", "--high-mem"],
            GpuType::G4 => vec!["--gpu", "G4"],
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            GpuType::T4 => "T4 16GB",
            GpuType::L4 => "L4 24GB",
            GpuType::A100_40 => "A100 40GB",
            GpuType::A100_80 => "A100 80GB",
            GpuType::G4 => "G4 96GB",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EngineType {
    LlamaServer,
    Vllm,
}

impl EngineType {
    pub fn as_str(self) -> &'static str {
        match self {
            EngineType::LlamaServer => "llama-server",
            EngineType::Vllm => "vllm",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KvCacheType {
    F16,
    Q8_0,
    Q4_0,
}

impl KvCacheType {
    pub fn as_cli_value(self) -> &'static str {
        match self {
            KvCacheType::F16 => "f16",
            KvCacheType::Q8_0 => "q8_0",
            KvCacheType::Q4_0 => "q4_0",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionPhase {
    Offline,
    Allocating,
    Provisioning,
    Downloading,
    Online,
    Stopping,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum BridgeEvent {
    Log {
        timestamp: String,
        source: String,
        level: String,
        message: String,
    },
    Phase {
        phase: SessionPhase,
        detail: String,
    },
    Hardware {
        gpu_name: String,
        cuda_version: Option<String>,
        vram_used_gb: Option<f64>,
        vram_total_gb: Option<f64>,
        disk_summary: Option<String>,
    },
    Ready {
        endpoint_url: String,
        tailscale_ip: String,
        port: u16,
        model_id: String,
        engine: String,
        gpu_name: Option<String>,
        vram_used_gb: Option<f64>,
        vram_total_gb: Option<f64>,
    },
    Stopped {
        session_name: Option<String>,
        all: bool,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentInfo {
    pub os: String,
    pub is_windows: bool,
    pub label: String,
    pub colab_found: bool,
    pub colab_version: Option<String>,
    pub resolved_binary: Option<String>,
    pub wsl_distros: Vec<String>,
    pub active_wsl_distro: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColabUsageInfo {
    pub balance_ccu: Option<f64>,
    pub usage_rate_per_hr: Option<f64>,
    pub active_assignments: Option<u32>,
    pub raw_output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColabSessionItem {
    pub name: String,
    pub endpoint: String,
    pub is_external: bool,
    pub gpu: Option<String>,
    pub shape: Option<String>,
    pub variant: Option<String>,
    pub status: Option<String>,
    pub raw_line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdoptSessionRequest {
    pub endpoint: String,
    pub session_name: String,
    #[serde(default)]
    pub gpu: Option<String>,
    #[serde(default)]
    pub shape: Option<String>,
    #[serde(default)]
    pub variant: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionsSnapshot {
    pub sessions: Vec<ColabSessionItem>,
    pub raw_sessions_output: String,
    pub raw_status_output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub colab_binary_path: String,
    pub wsl_distro: String,
    pub default_session_name: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            colab_binary_path: String::new(),
            wsl_distro: String::new(),
            default_session_name: "colab-llm".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub colab_binary_path: String,
    pub wsl_distro: String,
    pub default_session_name: String,
    pub has_tailscale_key: bool,
    pub tailscale_key_preview: Option<String>,
    pub has_hf_token: bool,
    pub hf_token_preview: Option<String>,
    pub secret_storage_backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSettingsRequest {
    pub colab_binary_path: String,
    pub wsl_distro: String,
    pub default_session_name: String,
    pub tailscale_authkey: Option<String>,
    pub clear_tailscale_key: bool,
    pub hf_token: Option<String>,
    pub clear_hf_token: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPreset {
    pub id: String,
    pub name: String,
    pub gpu: GpuType,
    pub engine: EngineType,
    pub model_id: String,
    pub ctx_size: u32,
    pub kv_cache_type: KvCacheType,
    pub lora_url: String,
    pub port: u16,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartSessionRequest {
    pub session_name: String,
    pub reuse_existing_vm: bool,
    #[serde(default)]
    pub existing_endpoint: Option<String>,
    #[serde(default)]
    pub existing_gpu: Option<String>,
    #[serde(default)]
    pub existing_shape: Option<String>,
    #[serde(default)]
    pub existing_variant: Option<String>,
    pub gpu: GpuType,
    pub engine: EngineType,
    pub model_id: String,
    pub ctx_size: u32,
    pub kv_cache_type: KvCacheType,
    pub lora_url: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotSwapRequest {
    pub session_name: String,
    pub engine: EngineType,
    pub model_id: String,
    pub ctx_size: u32,
    pub kv_cache_type: KvCacheType,
    pub lora_url: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestApiRequest {
    pub endpoint_url: String,
    pub model_hint: Option<String>,
    pub prompt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestApiResult {
    pub ok: bool,
    pub status_code: u16,
    pub model: String,
    pub response_text: String,
    pub latency_ms: u64,
    pub completion_tokens: u32,
    pub tokens_per_sec: f64,
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_args_match_official_colab_cli_rules() {
        assert_eq!(GpuType::T4.colab_cli_args(), vec!["--gpu", "T4"]);
        assert_eq!(GpuType::L4.colab_cli_args(), vec!["--gpu", "L4"]);
        assert_eq!(GpuType::A100_40.colab_cli_args(), vec!["--gpu", "A100"]);
        assert_eq!(
            GpuType::A100_80.colab_cli_args(),
            vec!["--gpu", "A100", "--high-mem"]
        );
        // G4 is single-shape and must never send --high-mem.
        assert_eq!(GpuType::G4.colab_cli_args(), vec!["--gpu", "G4"]);
    }

    #[test]
    fn kv_cache_serialization_and_cli_values() {
        assert_eq!(KvCacheType::F16.as_cli_value(), "f16");
        assert_eq!(KvCacheType::Q8_0.as_cli_value(), "q8_0");
        assert_eq!(KvCacheType::Q4_0.as_cli_value(), "q4_0");
    }
}
