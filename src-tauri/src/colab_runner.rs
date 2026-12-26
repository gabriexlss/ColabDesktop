#[cfg(not(target_os = "windows"))]
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use chrono::Local;
use regex::Regex;
use serde::Deserialize;
use tauri::ipc::Channel;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::models::{
    BridgeEvent, ColabSessionItem, ColabUsageInfo, EnvironmentInfo, SessionsSnapshot,
};

#[derive(Debug, Clone)]
pub struct ColabRunner {
    colab_path: Option<String>,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    wsl_distro: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ScriptRunOutcome {
    pub exit_code: i32,
    pub ready_emitted: bool,
}

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Deserialize)]
struct BridgeMetaPayload {
    gpu_name: String,
    cuda_version: Option<String>,
    vram_used_gb: Option<f64>,
    vram_total_gb: Option<f64>,
    disk_summary: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BridgeReadyPayload {
    endpoint_url: String,
    tailscale_ip: String,
    port: u16,
    model_id: String,
    engine: String,
    gpu_name: Option<String>,
    vram_used_gb: Option<f64>,
    vram_total_gb: Option<f64>,
}

#[cfg(not(target_os = "windows"))]
struct TempScriptGuard {
    path: PathBuf,
}

#[cfg(not(target_os = "windows"))]
impl Drop for TempScriptGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl ColabRunner {
    pub fn new(colab_path: Option<String>, wsl_distro: Option<String>) -> Self {
        let colab_path = colab_path
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let wsl_distro = wsl_distro
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self {
            colab_path,
            wsl_distro,
        }
    }

    pub async fn detect_environment(&self) -> EnvironmentInfo {
        #[cfg(target_os = "windows")]
        {
            let distros = list_wsl_distros().await;
            let active_distro = self.wsl_distro.clone().or_else(|| distros.first().cloned());
            let probe = self
                .run_capture(&["version".to_string()])
                .await
                .ok()
                .filter(|o| o.exit_code == 0);
            let colab_version = probe
                .as_ref()
                .map(|o| o.stdout.trim().to_string())
                .filter(|s| !s.is_empty());

            let resolved = if colab_version.is_some() {
                Some(
                    self.colab_path
                        .clone()
                        .unwrap_or_else(|| "colab (WSL 2)".to_string()),
                )
            } else {
                None
            };

            EnvironmentInfo {
                os: "windows".to_string(),
                is_windows: true,
                label: "Windows + WSL 2".to_string(),
                colab_found: colab_version.is_some(),
                colab_version,
                resolved_binary: resolved,
                wsl_distros: distros,
                active_wsl_distro: active_distro,
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let os_name = if cfg!(target_os = "macos") {
                "macos"
            } else {
                "linux"
            };
            let label = if cfg!(target_os = "macos") {
                "macOS nativo"
            } else {
                "Linux nativo"
            };
            let resolved = resolve_native_colab_binary(self.colab_path.as_deref());
            let colab_version = match &resolved {
                Some(bin) => run_native_capture(bin, &["version".to_string()])
                    .await
                    .ok()
                    .filter(|o| o.exit_code == 0)
                    .map(|o| o.stdout.trim().to_string())
                    .filter(|s| !s.is_empty()),
                None => None,
            };

            EnvironmentInfo {
                os: os_name.to_string(),
                is_windows: false,
                label: label.to_string(),
                colab_found: colab_version.is_some() || resolved.is_some(),
                colab_version,
                resolved_binary: resolved.map(|p| p.to_string_lossy().to_string()),
                wsl_distros: Vec::new(),
                active_wsl_distro: None,
            }
        }
    }

    pub async fn run_capture(&self, args: &[String]) -> Result<CommandOutput, String> {
        #[cfg(target_os = "windows")]
        {
            let colab_line = build_wsl_colab_line(self.colab_path.as_deref(), args);
            let wsl_args = build_wsl_command_args(self.wsl_distro.as_deref(), &colab_line);
            let mut cmd = Command::new("wsl.exe");
            configure_windows_command(&mut cmd);
            cmd.args(&wsl_args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            let out = cmd
                .output()
                .await
                .map_err(|e| format!("Falha ao executar wsl.exe: {e}"))?;

            Ok(CommandOutput {
                exit_code: out.status.code().unwrap_or(-1),
                stdout: decode_wsl_output(&out.stdout),
                stderr: decode_wsl_output(&out.stderr),
            })
        }

        #[cfg(not(target_os = "windows"))]
        {
            let bin = resolve_native_colab_binary(self.colab_path.as_deref()).ok_or_else(|| {
                "Binário 'colab' não encontrado. Instale com `uv tool install google-colab-cli` ou configure o caminho em Configurações."
                    .to_string()
            })?;
            run_native_capture(&bin, args).await
        }
    }

    pub async fn run_streaming(
        &self,
        args: &[String],
        channel: &Channel<BridgeEvent>,
        cancel: &Arc<AtomicBool>,
        secrets_to_redact: &[String],
    ) -> Result<ScriptRunOutcome, String> {
        #[cfg(target_os = "windows")]
        let mut cmd = {
            let colab_line = build_wsl_colab_line(self.colab_path.as_deref(), args);
            let wsl_args = build_wsl_command_args(self.wsl_distro.as_deref(), &colab_line);
            let mut c = Command::new("wsl.exe");
            configure_windows_command(&mut c);
            c.args(&wsl_args);
            c
        };

        #[cfg(not(target_os = "windows"))]
        let mut cmd = {
            let bin = resolve_native_colab_binary(self.colab_path.as_deref()).ok_or_else(|| {
                "Binário 'colab' não encontrado. Instale com `uv tool install google-colab-cli` ou configure o caminho em Configurações."
                    .to_string()
            })?;
            let mut c = Command::new(bin);
            c.args(args);
            c
        };

        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        stream_child_process(cmd, None, channel, cancel, secrets_to_redact).await
    }

    pub async fn exec_python_script(
        &self,
        session_name: &str,
        python_script: &str,
        channel: &Channel<BridgeEvent>,
        cancel: &Arc<AtomicBool>,
        secrets_to_redact: &[String],
    ) -> Result<ScriptRunOutcome, String> {
        #[cfg(target_os = "windows")]
        {
            let tmp_remote = format!("/tmp/colab_desktop_{}.py", uuid::Uuid::new_v4());
            let bin_expr = wsl_colab_binary_expr(self.colab_path.as_deref());
            let wrapper = format!(
                "umask 077; TMPF={}; trap 'rm -f \"$TMPF\"' EXIT; cat > \"$TMPF\" && {} exec -s {} -f \"$TMPF\"",
                shell_escape(&tmp_remote),
                bin_expr,
                shell_escape(session_name),
            );
            let wsl_args = build_wsl_command_args(self.wsl_distro.as_deref(), &wrapper);
            let mut cmd = Command::new("wsl.exe");
            configure_windows_command(&mut cmd);
            cmd.args(&wsl_args)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            stream_child_process(
                cmd,
                Some(python_script.to_string()),
                channel,
                cancel,
                secrets_to_redact,
            )
            .await
        }

        #[cfg(not(target_os = "windows"))]
        {
            let bin = resolve_native_colab_binary(self.colab_path.as_deref()).ok_or_else(|| {
                "Binário 'colab' não encontrado. Instale com `uv tool install google-colab-cli` ou configure o caminho em Configurações."
                    .to_string()
            })?;
            let tmp_path =
                std::env::temp_dir().join(format!("colab_desktop_{}.py", uuid::Uuid::new_v4()));
            write_private_script(&tmp_path, python_script.as_bytes())?;
            let _guard = TempScriptGuard {
                path: tmp_path.clone(),
            };

            let mut cmd = Command::new(bin);
            cmd.arg("exec")
                .arg("-s")
                .arg(session_name)
                .arg("-f")
                .arg(&tmp_path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            stream_child_process(cmd, None, channel, cancel, secrets_to_redact).await
        }
    }
}

#[cfg(target_os = "windows")]
fn configure_windows_command(cmd: &mut Command) {
    // tokio::process::Command::creation_flags delegates to std::os::windows::process::CommandExt
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.env("WSL_UTF8", "1");
}

#[cfg(target_os = "windows")]
async fn list_wsl_distros() -> Vec<String> {
    let mut cmd = Command::new("wsl.exe");
    configure_windows_command(&mut cmd);
    cmd.args(["-l", "-q"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(out) = cmd.output().await else {
        return Vec::new();
    };
    decode_wsl_output(&out.stdout)
        .lines()
        .map(|l| l.trim().trim_start_matches('\u{feff}').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

#[cfg(not(target_os = "windows"))]
async fn run_native_capture(bin: &Path, args: &[String]) -> Result<CommandOutput, String> {
    let out = Command::new(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Falha ao executar '{}': {e}", bin.display()))?;

    Ok(CommandOutput {
        exit_code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    })
}

#[cfg(not(target_os = "windows"))]
fn write_private_script(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("Falha ao gravar script temporário: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Falha ao proteger script temporário (0600): {e}"))?;
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn resolve_native_colab_binary(custom_path: Option<&str>) -> Option<PathBuf> {
    if let Some(raw) = custom_path.filter(|s| !s.trim().is_empty()) {
        let expanded = expand_tilde(raw.trim());
        let p = PathBuf::from(&expanded);
        if p.exists() {
            return Some(p);
        }
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("colab");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if let Some(home) = dirs::home_dir() {
        for rel in [".local/bin/colab", ".cargo/bin/colab"] {
            let candidate = home.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

async fn stream_child_process(
    mut cmd: Command,
    stdin_payload: Option<String>,
    channel: &Channel<BridgeEvent>,
    cancel: &Arc<AtomicBool>,
    secrets_to_redact: &[String],
) -> Result<ScriptRunOutcome, String> {
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Falha ao iniciar subprocesso: {e}"))?;

    if let Some(payload) = stdin_payload {
        if let Some(mut stdin) = child.stdin.take() {
            let write_res = stdin.write_all(payload.as_bytes()).await;
            let _ = stdin.shutdown().await;
            if let Err(e) = write_res {
                emit_log(
                    channel,
                    "colab",
                    "error",
                    format!("Falha ao enviar script via stdin: {e}"),
                );
            }
        }
    }

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Stdout indisponível".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Stderr indisponível".to_string())?;

    let ready_flag = Arc::new(AtomicBool::new(false));
    let ch_out = channel.clone();
    let secrets_out = secrets_to_redact.to_vec();
    let ready_out = Arc::clone(&ready_flag);
    let out_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if handle_structured_line(&line, &ch_out, &ready_out) {
                continue;
            }
            let sanitized = redact_secrets(&line, &secrets_out);
            let (source, level) = classify_log_line(&sanitized);
            emit_log(&ch_out, source, level, sanitized);
        }
    });

    let ch_err = channel.clone();
    let secrets_err = secrets_to_redact.to_vec();
    let err_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let sanitized = redact_secrets(&line, &secrets_err);
            let (source, _) = classify_log_line(&sanitized);
            emit_log(&ch_err, source, "stderr", sanitized);
        }
    });

    let exit_code = loop {
        tokio::select! {
            res = child.wait() => {
                match res {
                    Ok(status) => break status.code().unwrap_or(-1),
                    Err(e) => {
                        let _ = out_task.await;
                        let _ = err_task.await;
                        return Err(format!("Erro aguardando término do processo: {e}"));
                    }
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => {
                if cancel.load(Ordering::SeqCst) {
                    emit_log(
                        channel,
                        "colab",
                        "info",
                        "Cancelando operação em andamento...".to_string(),
                    );
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    break -2;
                }
            }
        }
    };

    let _ = out_task.await;
    let _ = err_task.await;

    Ok(ScriptRunOutcome {
        exit_code,
        ready_emitted: ready_flag.load(Ordering::SeqCst),
    })
}

fn handle_structured_line(
    line: &str,
    channel: &Channel<BridgeEvent>,
    ready_flag: &Arc<AtomicBool>,
) -> bool {
    let trimmed = line.trim();
    if let Some(json_str) = trimmed.strip_prefix("[BRIDGE_META] ") {
        if let Ok(meta) = serde_json::from_str::<BridgeMetaPayload>(json_str) {
            let _ = channel.send(BridgeEvent::Hardware {
                gpu_name: meta.gpu_name,
                cuda_version: meta.cuda_version,
                vram_used_gb: meta.vram_used_gb,
                vram_total_gb: meta.vram_total_gb,
                disk_summary: meta.disk_summary,
            });
            return true;
        }
    }
    if let Some(json_str) = trimmed.strip_prefix("[BRIDGE_READY] ") {
        if let Ok(ready) = serde_json::from_str::<BridgeReadyPayload>(json_str) {
            ready_flag.store(true, Ordering::SeqCst);
            let _ = channel.send(BridgeEvent::Ready {
                endpoint_url: ready.endpoint_url,
                tailscale_ip: ready.tailscale_ip,
                port: ready.port,
                model_id: ready.model_id,
                engine: ready.engine,
                gpu_name: ready.gpu_name,
                vram_used_gb: ready.vram_used_gb,
                vram_total_gb: ready.vram_total_gb,
            });
            return true;
        }
    }
    false
}

pub fn emit_log(channel: &Channel<BridgeEvent>, source: &str, level: &str, message: String) {
    let _ = channel.send(BridgeEvent::Log {
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        source: source.to_string(),
        level: level.to_string(),
        message,
    });
}

pub fn redact_secrets(input: &str, secrets: &[String]) -> String {
    let mut output = input.to_string();
    for secret in secrets {
        let trimmed = secret.trim();
        if !trimmed.is_empty() && output.contains(trimmed) {
            output = output.replace(trimmed, "***");
        }
    }
    output
}

#[allow(dead_code)]
pub fn expand_tilde(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().to_string();
        }
    }
    path.to_string()
}

/// POSIX single-quote escaping safe for passing arguments into `bash -lc`.
#[allow(dead_code)]
pub fn shell_escape(arg: &str) -> String {
    if arg.is_empty() {
        return "''".to_string();
    }
    let escaped = arg.replace('\'', "'\"'\"'");
    format!("'{escaped}'")
}

#[allow(dead_code)]
pub fn wsl_colab_binary_expr(colab_path: Option<&str>) -> String {
    match colab_path.map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => {
            if let Some(rest) = custom.strip_prefix("~/") {
                format!("\"$HOME\"/{}", shell_escape(rest))
            } else {
                shell_escape(custom)
            }
        }
        None => "PATH=\"$HOME/.local/bin:$PATH\" command -v colab >/dev/null 2>&1 && PATH=\"$HOME/.local/bin:$PATH\" colab || { echo 'colab not found in WSL PATH' >&2; exit 127; }".to_string(),
    }
}

#[allow(dead_code)]
pub fn build_wsl_colab_line(colab_path: Option<&str>, args: &[String]) -> String {
    let joined_args = args
        .iter()
        .map(|a| shell_escape(a))
        .collect::<Vec<_>>()
        .join(" ");
    match colab_path.map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => {
            let bin = if let Some(rest) = custom.strip_prefix("~/") {
                format!("\"$HOME\"/{}", shell_escape(rest))
            } else {
                shell_escape(custom)
            };
            format!("{bin} {joined_args}")
        }
        None => format!("export PATH=\"$HOME/.local/bin:$PATH\"; exec colab {joined_args}"),
    }
}

#[allow(dead_code)]
pub fn build_wsl_command_args(wsl_distro: Option<&str>, bash_script: &str) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(distro) = wsl_distro.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-d".to_string());
        args.push(distro.to_string());
    }
    args.push("--".to_string());
    args.push("bash".to_string());
    args.push("-lc".to_string());
    args.push(bash_script.to_string());
    args
}

/// Decodes `wsl.exe` output whether encoded as UTF-8 or UTF-16LE (common on Windows).
#[allow(dead_code)]
pub fn decode_wsl_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let has_nul = bytes.contains(&0);
    if (bytes.starts_with(&[0xFF, 0xFE]) || has_nul) && bytes.len().is_multiple_of(2) {
        let slice = if bytes.starts_with(&[0xFF, 0xFE]) {
            &bytes[2..]
        } else {
            bytes
        };
        let utf16: Vec<u16> = slice
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&utf16)
            .trim_end_matches('\0')
            .to_string();
    }
    String::from_utf8_lossy(bytes).to_string()
}

pub fn classify_log_line(line: &str) -> (&'static str, &'static str) {
    let lower = line.to_lowercase();
    let source = if lower.starts_with("[gpu]") {
        "gpu"
    } else if lower.starts_with("[disk]") {
        "disk"
    } else if lower.starts_with("[tailscale]") {
        "tailscale"
    } else if lower.starts_with("[hf]") {
        "hf"
    } else if lower.starts_with("[llama.cpp]") {
        "llama.cpp"
    } else if lower.starts_with("[vllm]") {
        "vLLM"
    } else if lower.starts_with("[health]") {
        "health"
    } else if lower.starts_with("[server]") {
        "server"
    } else {
        "colab"
    };

    let level = if lower.contains("erro")
        || lower.contains("error")
        || lower.contains("falha")
        || lower.contains("failed")
        || lower.contains("http 429")
    {
        "error"
    } else if lower.contains("200 ok")
        || lower.contains("pronta")
        || lower.contains("ativo em 100.")
        || lower.contains("detectada")
        || lower.contains("ready")
    {
        "success"
    } else {
        "stdout"
    };

    (source, level)
}

pub fn parse_colab_usage(output: &str) -> ColabUsageInfo {
    let balance_re =
        Regex::new(r"(?i)(?:balance|saldo)[:\s]+([0-9]+(?:[.,][0-9]+)?)").expect("regex");
    let rate_re = Regex::new(r"(?i)(?:rate|taxa)[:\s]+([0-9]+(?:[.,][0-9]+)?)").expect("regex");
    let active_re = Regex::new(r"(?i)(?:active assignments|ativos|sessões ativas)[:\s]+([0-9]+)")
        .expect("regex");

    let parse_num = |re: &Regex| -> Option<f64> {
        re.captures(output)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().replace(',', ".").parse::<f64>().ok())
    };

    let active_assignments = active_re
        .captures(output)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<u32>().ok());

    ColabUsageInfo {
        balance_ccu: parse_num(&balance_re),
        usage_rate_per_hr: parse_num(&rate_re),
        active_assignments,
        raw_output: output.trim().to_string(),
    }
}

pub fn parse_colab_sessions(sessions_out: &str, status_out: &str) -> SessionsSnapshot {
    let mut sessions = Vec::new();
    let gpu_re = Regex::new(r"(?i)\b(A100|G4|H100|L4|T4)\b").expect("regex");
    let shape_re = Regex::new(r"(?i)\b(high[-_ ]?mem|high[-_ ]?ram|hm|standard)\b").expect("regex");

    for raw in sessions_out.lines() {
        let line = raw.trim();
        if line.is_empty()
            || line.to_lowercase().contains("no active sessions")
            || line.starts_with("---")
            || line.starts_with("===")
            || line.to_lowercase().starts_with("session ")
            || line.to_lowercase().starts_with("name ")
        {
            continue;
        }
        let tokens: Vec<&str> = line
            .split(|c: char| c.is_whitespace() || c == '|' || c == '\t')
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            continue;
        }
        let name = tokens[0]
            .trim_matches(|c: char| c == ':' || c == '[' || c == ']')
            .to_string();
        if name.is_empty() || name.eq_ignore_ascii_case("id") || name == "?" {
            continue;
        }

        let gpu = gpu_re.find(line).map(|m| m.as_str().to_ascii_uppercase());
        let shape = shape_re.find(line).map(|m| m.as_str().to_string());
        let status = if line.to_lowercase().contains("busy") {
            Some("BUSY".to_string())
        } else if line.to_lowercase().contains("idle") {
            Some("IDLE".to_string())
        } else {
            Some("ACTIVE".to_string())
        };

        sessions.push(ColabSessionItem {
            name,
            gpu,
            shape,
            status,
            raw_line: line.to_string(),
        });
    }

    SessionsSnapshot {
        sessions,
        raw_sessions_output: sessions_out.trim().to_string(),
        raw_status_output: status_out.trim().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_escape_wraps_and_escapes_single_quotes() {
        assert_eq!(shell_escape("colab-llm"), "'colab-llm'");
        assert_eq!(shell_escape("a'b"), "'a'\"'\"'b'");
        assert_eq!(shell_escape(""), "''");
    }

    #[test]
    fn builds_wsl_args_with_and_without_distro() {
        let with_distro = build_wsl_command_args(Some("Ubuntu-24.04"), "colab usage");
        assert_eq!(
            with_distro,
            vec!["-d", "Ubuntu-24.04", "--", "bash", "-lc", "colab usage"]
        );
        let default_distro = build_wsl_command_args(None, "colab sessions");
        assert_eq!(default_distro, vec!["--", "bash", "-lc", "colab sessions"]);
    }

    #[test]
    fn decodes_utf16le_and_utf8_wsl_output() {
        let utf16_bytes: Vec<u8> = "Ubuntu-24.04\r\n"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        assert_eq!(decode_wsl_output(&utf16_bytes), "Ubuntu-24.04\r\n");
        assert_eq!(decode_wsl_output(b"Debian\n"), "Debian\n");
    }

    #[test]
    fn parses_official_colab_usage_output() {
        let sample =
            "Current balance: 440.50 compute units\nUsage rate: 4.2/hr\nActive assignments: 1\n";
        let info = parse_colab_usage(sample);
        assert_eq!(info.balance_ccu, Some(440.50));
        assert_eq!(info.usage_rate_per_hr, Some(4.2));
        assert_eq!(info.active_assignments, Some(1));
    }

    #[test]
    fn parses_colab_sessions_lines() {
        let sample = "NAME       HARDWARE  SHAPE     STATUS\ncolab-llm  A100      high-mem  IDLE\n";
        let snap = parse_colab_sessions(sample, "");
        assert_eq!(snap.sessions.len(), 1);
        assert_eq!(snap.sessions[0].name, "colab-llm");
        assert_eq!(snap.sessions[0].gpu.as_deref(), Some("A100"));
        assert_eq!(snap.sessions[0].shape.as_deref(), Some("high-mem"));
        assert_eq!(snap.sessions[0].status.as_deref(), Some("IDLE"));
    }

    #[test]
    fn redacts_secrets_in_logs() {
        let redacted = redact_secrets(
            "auth failed with tskey-auth-secret-1234",
            &["tskey-auth-secret-1234".to_string()],
        );
        assert_eq!(redacted, "auth failed with ***");
    }
}
