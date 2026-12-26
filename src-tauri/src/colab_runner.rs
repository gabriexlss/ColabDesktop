use std::collections::HashMap;
#[cfg(not(target_os = "windows"))]
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::Local;
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Value};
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
            .map(|s| normalize_colab_path(&s))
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
            let mut active_distro = self.wsl_distro.clone();
            let mut probe =
                probe_wsl_colab(self.wsl_distro.as_deref(), self.colab_path.as_deref()).await;

            if probe.is_none() && self.wsl_distro.is_none() {
                for distro in &distros {
                    if distro.to_lowercase().starts_with("docker-desktop") {
                        continue;
                    }
                    if let Some(found) =
                        probe_wsl_colab(Some(distro.as_str()), self.colab_path.as_deref()).await
                    {
                        active_distro = Some(distro.clone());
                        probe = Some(found);
                        break;
                    }
                }
            }

            if active_distro.is_none() {
                active_distro = distros
                    .iter()
                    .find(|d| !d.to_lowercase().starts_with("docker-desktop"))
                    .cloned()
                    .or_else(|| distros.first().cloned());
            }

            let (resolved, colab_version) = match probe {
                Some((bin, ver)) => (Some(bin), ver),
                None => (None, None),
            };

            EnvironmentInfo {
                os: "windows".to_string(),
                is_windows: true,
                label: "Windows + WSL 2".to_string(),
                colab_found: resolved.is_some(),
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
            let wrapper = build_wsl_exec_script_wrapper(
                self.colab_path.as_deref(),
                &tmp_remote,
                session_name,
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

    pub async fn adopt_session(
        &self,
        endpoint: &str,
        session_name: &str,
        gpu: Option<&str>,
        shape: Option<&str>,
        variant: Option<&str>,
    ) -> Result<String, String> {
        let ep = endpoint.trim();
        let name = session_name.trim();
        if ep.is_empty() || ep.contains(char::is_whitespace) {
            return Err("Endpoint ID inválido.".to_string());
        }
        if name.is_empty() || name == "?" || name.contains(char::is_whitespace) {
            return Err(
                "Informe um nome de sessão válido (sem espaços e diferente de '?').".to_string(),
            );
        }

        let entry = build_adopted_session_entry(name, ep, gpu, shape, variant);

        #[cfg(target_os = "windows")]
        {
            let py_cmd = build_wsl_adopt_sessions_script(name, &entry);
            let wsl_args = build_wsl_command_args(self.wsl_distro.as_deref(), &py_cmd);
            let mut cmd = Command::new("wsl.exe");
            configure_windows_command(&mut cmd);
            cmd.args(&wsl_args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            let out = cmd
                .output()
                .await
                .map_err(|e| format!("Falha ao atualizar sessions.json no WSL: {e}"))?;
            if !out.status.success() {
                let err = decode_wsl_output(&out.stderr);
                return Err(format!(
                    "Falha ao registrar sessão '{name}' em ~/.config/colab-cli/sessions.json: {}",
                    err.trim()
                ));
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            write_native_adopted_session(name, &entry)?;
        }

        let status_out = self
            .run_capture(&["status".to_string(), "-s".to_string(), name.to_string()])
            .await?;

        if status_out.exit_code != 0 {
            let detail = if !status_out.stderr.trim().is_empty() {
                status_out.stderr.trim()
            } else {
                status_out.stdout.trim()
            };
            return Err(format!(
                "A sessão '{ep}' não pôde ser validada no backend do Google Colab: {detail}"
            ));
        }

        Ok(status_out.stdout.trim().to_string())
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
        .replace('\0', "")
        .lines()
        .map(|l| l.trim().trim_start_matches('\u{feff}').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

#[cfg(target_os = "windows")]
async fn probe_wsl_colab(
    wsl_distro: Option<&str>,
    colab_path: Option<&str>,
) -> Option<(String, Option<String>)> {
    let resolve = build_wsl_colab_resolve_snippet(colab_path);
    let script = format!(
        "{resolve}; printf 'BIN:%s\\n' \"$COLAB_BIN\"; ver=\"$(\"$COLAB_BIN\" version 2>&1 || true)\"; printf 'VER:%s\\n' \"$ver\""
    );
    let wsl_args = build_wsl_command_args(wsl_distro, &script);
    let mut cmd = Command::new("wsl.exe");
    configure_windows_command(&mut cmd);
    cmd.args(&wsl_args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let out = cmd.output().await.ok()?;
    if !out.status.success() {
        return None;
    }

    let stdout = decode_wsl_output(&out.stdout);
    let mut bin: Option<String> = None;
    let mut ver: Option<String> = None;
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(b) = trimmed.strip_prefix("BIN:") {
            let b = b.trim();
            if !b.is_empty() {
                bin = Some(b.to_string());
            }
        } else if let Some(v) = trimmed.strip_prefix("VER:") {
            let v = v.trim();
            if !v.is_empty() {
                ver = Some(v.to_string());
            }
        }
    }

    bin.map(|b| (b, ver))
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

/// Normalizes user-provided `colab` binary paths across Linux/macOS and WSL 2.
/// Fixes common mistakes like `~/home/user/.local/bin/colab`, WSL UNC paths
/// (`\\wsl.localhost\Ubuntu\home\user\...`), surrounding quotes, or directory paths.
pub fn normalize_colab_path(raw: &str) -> String {
    let mut cleaned = raw.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if cleaned.is_empty() {
        return String::new();
    }

    let mut owned = cleaned.to_string();

    // Convert WSL UNC paths like \\wsl.localhost\Ubuntu-24.04\home\user\.local\bin\colab
    // or \\wsl$\Ubuntu-24.04\home\user\.local\bin\colab to POSIX absolute paths.
    let lower = owned.to_lowercase();
    for prefix in [
        "\\\\wsl.localhost\\",
        "\\\\wsl$\\",
        "//wsl.localhost/",
        "//wsl$/",
    ] {
        if lower.starts_with(prefix) {
            let rest = owned[prefix.len()..].replace('\\', "/");
            if let Some(slash_idx) = rest.find('/') {
                owned = rest[slash_idx..].to_string();
            }
            break;
        }
    }

    if owned.starts_with("~/")
        || owned.starts_with("~\\")
        || owned.starts_with("$HOME/")
        || owned.starts_with("$HOME\\")
        || owned.starts_with('/')
    {
        owned = owned.replace('\\', "/");
    }

    // Prevent `~/home/user/...` from expanding to `$HOME/home/user/...`.
    for bad_prefix in [
        "~/home/", "~/usr/", "~/opt/", "~/bin/", "~/var/", "~/root/", "~//",
    ] {
        if owned.starts_with(bad_prefix) {
            let without_tilde = owned.strip_prefix('~').unwrap_or(&owned);
            owned = format!("/{}", without_tilde.trim_start_matches('/'));
            break;
        }
    }

    cleaned = owned.trim();
    if cleaned.len() > 1 {
        cleaned = cleaned.trim_end_matches('/');
    }

    if cleaned.ends_with("/.local/bin") || cleaned.ends_with("/bin") {
        format!("{cleaned}/colab")
    } else {
        cleaned.to_string()
    }
}

#[allow(dead_code)]
pub fn expand_tilde(path: &str) -> String {
    let normalized = normalize_colab_path(path);
    if let Some(rest) = normalized.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().to_string();
        }
    }
    normalized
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
pub fn build_wsl_colab_resolve_snippet(colab_path: Option<&str>) -> String {
    let path_setup = r#"export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$HOME/.pyenv/shims:$HOME/miniconda3/bin:$HOME/anaconda3/bin:/usr/local/bin:$PATH"; [ -f "$HOME/.local/bin/env" ] && . "$HOME/.local/bin/env" >/dev/null 2>&1 || true; if [ -z "${XDG_RUNTIME_DIR:-}" ] && [ -d "/run/user/$(id -u)" ]; then export XDG_RUNTIME_DIR="/run/user/$(id -u)"; fi; if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ] && [ -S "/run/user/$(id -u)/bus" ]; then export DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus"; fi"#;

    let normalized = colab_path
        .map(normalize_colab_path)
        .filter(|s| !s.is_empty());

    match normalized {
        Some(custom) => {
            let assign = if let Some(rest) = custom.strip_prefix("~/") {
                format!("COLAB_BIN=\"$HOME\"/{}", shell_escape(rest))
            } else if let Some(rest) = custom.strip_prefix("$HOME/") {
                format!("COLAB_BIN=\"$HOME\"/{}", shell_escape(rest))
            } else {
                format!("COLAB_BIN={}", shell_escape(&custom))
            };
            format!(
                "{path_setup}; {assign}; [ -x \"$COLAB_BIN\" ] || {{ echo \"Binario colab nao encontrado em: $COLAB_BIN - deixe o caminho em branco nas Configuracoes para deteccao automatica\" >&2; exit 127; }}"
            )
        }
        None => format!(
            "{path_setup}; COLAB_BIN=\"$(command -v colab 2>/dev/null || true)\"; if [ -z \"$COLAB_BIN\" ]; then for cand in \"$HOME/.local/bin/colab\" \"$HOME/.local/share/uv/tools/google-colab-cli/bin/colab\" \"/usr/local/bin/colab\"; do if [ -x \"$cand\" ]; then COLAB_BIN=\"$cand\"; break; fi; done; fi; if [ -z \"$COLAB_BIN\" ]; then echo \"colab nao encontrado no PATH do WSL: $HOME/.local/bin\" >&2; exit 127; fi"
        ),
    }
}

#[allow(dead_code)]
pub fn build_wsl_colab_line(colab_path: Option<&str>, args: &[String]) -> String {
    let resolve = build_wsl_colab_resolve_snippet(colab_path);
    let joined_args = args
        .iter()
        .map(|a| shell_escape(a))
        .collect::<Vec<_>>()
        .join(" ");
    format!("{resolve}; exec \"$COLAB_BIN\" {joined_args}")
}

#[allow(dead_code)]
pub fn build_wsl_exec_script_wrapper(
    colab_path: Option<&str>,
    tmp_remote: &str,
    session_name: &str,
) -> String {
    let resolve = build_wsl_colab_resolve_snippet(colab_path);
    format!(
        "{resolve}; umask 077; TMPF={}; trap 'rm -f \"$TMPF\"' EXIT; cat > \"$TMPF\" && \"$COLAB_BIN\" exec -s {} -f \"$TMPF\"",
        shell_escape(tmp_remote),
        shell_escape(session_name),
    )
}

#[allow(dead_code)]
pub fn build_wsl_command_args(wsl_distro: Option<&str>, bash_script: &str) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(distro) = wsl_distro.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-d".to_string());
        args.push(distro.to_string());
    }
    // Use `--exec` instead of `--` so wsl.exe bypasses the distro's outer login shell,
    // avoiding premature $VAR expansion, stripped quotes, and non-bash default shell quirks.
    args.push("--exec".to_string());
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

pub fn build_adopted_session_entry(
    session_name: &str,
    endpoint: &str,
    gpu: Option<&str>,
    shape: Option<&str>,
    variant: Option<&str>,
) -> Value {
    let accel = match gpu.map(str::trim).filter(|s| !s.is_empty()) {
        Some(g) if g.eq_ignore_ascii_case("CPU") || g.eq_ignore_ascii_case("NONE") => {
            "NONE".to_string()
        }
        Some(g) => g.to_ascii_uppercase(),
        None => "NONE".to_string(),
    };

    let machine_shape = match shape.map(|s| s.trim().to_ascii_uppercase()) {
        Some(ref s) if s.contains("HIGH") || s == "HM" => "HIGH_RAM".to_string(),
        _ => "STANDARD".to_string(),
    };

    let var = match variant.map(|s| s.trim().to_ascii_uppercase()).as_deref() {
        Some("GPU") => "GPU".to_string(),
        Some("TPU") => "TPU".to_string(),
        Some("DEFAULT") => "DEFAULT".to_string(),
        _ if accel != "NONE" => "GPU".to_string(),
        _ => "DEFAULT".to_string(),
    };

    json!({
        "name": session_name.trim(),
        "token": "",
        "url": "",
        "endpoint": endpoint.trim(),
        "token_expires_at": Value::Null,
        "variant": var,
        "accelerator": accel,
        "machine_shape": machine_shape,
    })
}

#[allow(dead_code)]
pub fn build_wsl_adopt_sessions_script(session_name: &str, entry: &Value) -> String {
    let payload = json!({
        "name": session_name.trim(),
        "entry": entry,
    });
    let b64 = BASE64.encode(payload.to_string().as_bytes());
    let py_code = format!(
        "import base64,json,os,pathlib; p=json.loads(base64.b64decode('{b64}').decode()); d=pathlib.Path.home()/'.config'/'colab-cli'; d.mkdir(parents=True,exist_ok=True); f=d/'sessions.json'; data=json.loads(f.read_text()) if f.exists() and f.read_text().strip() else {{}}; ep=p['entry']['endpoint']; data={{k:v for k,v in data.items() if k==p['name'] or v.get('endpoint')!=ep}}; data[p['name']]=p['entry']; tmp=d/'sessions.json.tmp'; tmp.write_text(json.dumps(data,indent=2)); os.chmod(tmp,0o600); os.replace(tmp,f)"
    );
    format!(
        "export PATH=\"$HOME/.local/bin:/usr/local/bin:$PATH\"; python3 -c {}",
        shell_escape(&py_code)
    )
}

#[cfg(not(target_os = "windows"))]
fn write_native_adopted_session(session_name: &str, entry: &Value) -> Result<(), String> {
    let home = dirs::home_dir()
        .ok_or_else(|| "Diretório HOME não encontrado para salvar sessions.json.".to_string())?;
    let dir = home.join(".config").join("colab-cli");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Falha ao criar {}: {e}", dir.display()))?;
    let path = dir.join("sessions.json");
    let mut map: serde_json::Map<String, Value> = if path.exists() {
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    } else {
        serde_json::Map::new()
    };

    let ep = entry.get("endpoint").and_then(Value::as_str).unwrap_or("");
    map.retain(|k, v| {
        k == session_name || v.get("endpoint").and_then(Value::as_str).unwrap_or("") != ep
    });
    map.insert(session_name.to_string(), entry.clone());

    let serialized = serde_json::to_string_pretty(&map)
        .map_err(|e| format!("Falha ao serializar sessions.json: {e}"))?;
    let tmp = dir.join("sessions.json.tmp");
    write_private_script(&tmp, serialized.as_bytes())?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Falha ao gravar {}: {e}", path.display()))?;
    Ok(())
}

pub fn parse_colab_sessions(sessions_out: &str, status_out: &str) -> SessionsSnapshot {
    let mut sessions = Vec::new();
    let gpu_re = Regex::new(r"(?i)\b(A100|G4|H100|L4|T4|V5E1|V6E1|CPU)\b").expect("regex");
    let shape_re = Regex::new(r"(?i)\b(high[-_ ]?mem|high[-_ ]?ram|hm|standard)\b").expect("regex");
    let official_re = Regex::new(r"^\[([^\]]+)\]\s+(\S+)(?:\s*\|\s*(.*))?$").expect("regex");

    // Extract status lookup from `colab status` output (keyed by both name and endpoint).
    let mut status_by_key: HashMap<String, String> = HashMap::new();
    for raw in status_out.lines() {
        let line = raw.trim();
        if let Some(caps) = official_re.captures(line) {
            let s_name = caps.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            let s_ep = caps.get(2).map(|m| m.as_str().trim()).unwrap_or("");
            let rest = caps.get(3).map(|m| m.as_str()).unwrap_or("");
            for part in rest.split('|') {
                let p = part.trim();
                if let Some(st) = p.strip_prefix("Status:") {
                    let st = st.trim().to_string();
                    if !st.is_empty() {
                        if !s_name.is_empty() {
                            status_by_key.insert(s_name.to_string(), st.clone());
                        }
                        if !s_ep.is_empty() {
                            status_by_key.insert(s_ep.to_string(), st);
                        }
                    }
                }
            }
        }
    }

    for raw in sessions_out.lines() {
        let line = raw.trim();
        let lower = line.to_lowercase();
        if line.is_empty()
            || lower.contains("no active sessions")
            || line.starts_with("---")
            || line.starts_with("===")
            || lower.starts_with("session ")
            || lower.starts_with("name ")
        {
            continue;
        }

        // Official format: `[name] endpoint | Hardware: X | Shape: Y | Variant: Z[ | Status: W]`
        if let Some(caps) = official_re.captures(line) {
            let name = caps.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            let endpoint = caps.get(2).map(|m| m.as_str().trim()).unwrap_or("");
            let rest = caps.get(3).map(|m| m.as_str()).unwrap_or("");
            if name.is_empty() || endpoint.is_empty() {
                continue;
            }
            let is_external = name == "?";

            let mut gpu: Option<String> = None;
            let mut shape: Option<String> = None;
            let mut variant: Option<String> = None;
            let mut status: Option<String> = None;

            for part in rest.split('|') {
                let p = part.trim();
                if let Some(v) = p.strip_prefix("Hardware:") {
                    let val = v.trim();
                    if !val.is_empty() {
                        gpu = Some(val.to_ascii_uppercase());
                    }
                } else if let Some(v) = p.strip_prefix("Shape:") {
                    let val = v.trim();
                    if !val.is_empty() {
                        shape = Some(val.to_string());
                    }
                } else if let Some(v) = p.strip_prefix("Variant:") {
                    let val = v.trim();
                    if !val.is_empty() {
                        variant = Some(val.to_ascii_uppercase());
                    }
                } else if let Some(v) = p.strip_prefix("Status:") {
                    let val = v.trim();
                    if !val.is_empty() {
                        status = Some(val.to_string());
                    }
                }
            }

            if status.is_none() {
                status = status_by_key
                    .get(endpoint)
                    .or_else(|| status_by_key.get(name))
                    .cloned()
                    .or_else(|| {
                        if is_external {
                            Some("Web (não vinculada)".to_string())
                        } else {
                            Some("ACTIVE".to_string())
                        }
                    });
            }

            sessions.push(ColabSessionItem {
                name: name.to_string(),
                endpoint: endpoint.to_string(),
                is_external,
                gpu,
                shape,
                variant,
                status,
                raw_line: line.to_string(),
            });
            continue;
        }

        // Fallback for simple whitespace-separated tabular outputs.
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
        if name.is_empty() || name.eq_ignore_ascii_case("id") {
            continue;
        }
        let is_external = name == "?";
        let endpoint = if is_external && tokens.len() >= 2 {
            tokens[1].to_string()
        } else {
            name.clone()
        };

        let gpu = gpu_re.find(line).map(|m| m.as_str().to_ascii_uppercase());
        let variant = gpu.as_deref().map(|g| {
            if g == "CPU" {
                "DEFAULT".to_string()
            } else {
                "GPU".to_string()
            }
        });
        let shape = shape_re.find(line).map(|m| m.as_str().to_string());
        let status = if is_external {
            Some("Web (não vinculada)".to_string())
        } else if lower.contains("busy") {
            Some("BUSY".to_string())
        } else if lower.contains("idle") {
            Some("IDLE".to_string())
        } else {
            Some("ACTIVE".to_string())
        };

        sessions.push(ColabSessionItem {
            name,
            endpoint,
            is_external,
            gpu,
            shape,
            variant,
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
            vec!["-d", "Ubuntu-24.04", "--exec", "bash", "-lc", "colab usage"]
        );
        let default_distro = build_wsl_command_args(None, "colab sessions");
        assert_eq!(
            default_distro,
            vec!["--exec", "bash", "-lc", "colab sessions"]
        );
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

    #[test]
    fn normalizes_duplicated_tilde_home_and_unc_paths() {
        assert_eq!(
            normalize_colab_path("~/home/gabriexlss/.local/bin/colab"),
            "/home/gabriexlss/.local/bin/colab"
        );
        assert_eq!(
            normalize_colab_path("~/.local/bin/colab"),
            "~/.local/bin/colab"
        );
        assert_eq!(normalize_colab_path("~/.local/bin"), "~/.local/bin/colab");
        assert_eq!(
            normalize_colab_path(r"\\wsl.localhost\Ubuntu-24.04\home\user\.local\bin\colab"),
            "/home/user/.local/bin/colab"
        );
        assert_eq!(
            normalize_colab_path(r"  '/home/user/.local/bin/colab'  "),
            "/home/user/.local/bin/colab"
        );
        assert_eq!(normalize_colab_path(r#"  ""  "#), "");
    }

    #[test]
    fn wsl_exec_wrapper_sets_colab_bin_before_exec() {
        let wrapper = build_wsl_exec_script_wrapper(None, "/tmp/test.py", "colab-llm");
        assert!(wrapper.contains("COLAB_BIN="));
        assert!(wrapper.contains("\"$COLAB_BIN\" exec -s 'colab-llm' -f \"$TMPF\""));
        assert!(!wrapper.contains("exit 127; } exec"));
    }

    #[test]
    fn wsl_colab_line_handles_tilde_home_and_auto() {
        let args = vec!["usage".to_string()];

        let auto_line = build_wsl_colab_line(None, &args);
        assert!(auto_line.contains("command -v colab"));
        assert!(auto_line.contains("exec \"$COLAB_BIN\" 'usage'"));

        let tilde_line = build_wsl_colab_line(Some("~/.local/bin/colab"), &args);
        assert!(tilde_line.contains("COLAB_BIN=\"$HOME\"/'.local/bin/colab'"));

        let home_var_line = build_wsl_colab_line(Some("$HOME/.local/bin/colab"), &args);
        assert!(home_var_line.contains("COLAB_BIN=\"$HOME\"/'.local/bin/colab'"));

        let bad_tilde_home = build_wsl_colab_line(Some("~/home/user/.local/bin/colab"), &args);
        assert!(bad_tilde_home.contains("COLAB_BIN='/home/user/.local/bin/colab'"));
        assert!(!bad_tilde_home.contains("$HOME\"/'home/"));
    }

    #[cfg(unix)]
    #[test]
    fn generated_wsl_bash_scripts_pass_real_bash_syntax_and_execution() {
        use std::os::unix::fs::PermissionsExt;

        let args = vec!["usage".to_string()];
        let auto_line = build_wsl_colab_line(None, &args);
        let custom_line = build_wsl_colab_line(Some("/home/user/.local/bin/colab"), &args);
        let exec_auto = build_wsl_exec_script_wrapper(None, "/tmp/script.py", "colab-llm");
        let exec_custom =
            build_wsl_exec_script_wrapper(Some("~/.local/bin/colab"), "/tmp/script.py", "s1");

        for script in [&auto_line, &custom_line, &exec_auto, &exec_custom] {
            assert!(
                !script.contains('\n'),
                "WSL script must be single-line: {script}"
            );
            let check = std::process::Command::new("bash")
                .args(["-n", "-c", script])
                .output()
                .expect("run bash -n");
            assert!(
                check.status.success(),
                "bash -n failed for `{script}`: {}",
                String::from_utf8_lossy(&check.stderr)
            );
        }

        let dir = std::env::temp_dir().join(format!("colab_bash_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake_colab = dir.join("colab");
        std::fs::write(
            &fake_colab,
            "#!/usr/bin/env bash\nif [ \"$1\" = \"usage\" ]; then echo \"Current balance: 123.45 compute units\"; fi\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake_colab, std::fs::Permissions::from_mode(0o755)).unwrap();

        let run_script = build_wsl_colab_line(Some(&fake_colab.to_string_lossy()), &args);
        let out = std::process::Command::new("bash")
            .args(["-lc", &run_script])
            .output()
            .expect("run bash -lc");
        let _ = std::fs::remove_dir_all(&dir);

        assert!(
            out.status.success(),
            "bash -lc failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("Current balance: 123.45"));
    }

    #[test]
    fn parses_official_colab_sessions_including_browser_external_sessions() {
        let sessions_out = "\
[?] m-s-abc123 | Hardware: G4 | Shape: STANDARD | Variant: GPU\n\
[colab-llm] m-s-xyz789 | Hardware: A100 | Shape: HIGH_RAM | Variant: GPU\n";
        let status_out =
            "[colab-llm] m-s-xyz789 | Hardware: A100 | Shape: HIGH_RAM | Variant: GPU | Status: IDLE\n";
        let snap = parse_colab_sessions(sessions_out, status_out);
        assert_eq!(snap.sessions.len(), 2);

        let web = &snap.sessions[0];
        assert_eq!(web.name, "?");
        assert_eq!(web.endpoint, "m-s-abc123");
        assert!(web.is_external);
        assert_eq!(web.gpu.as_deref(), Some("G4"));
        assert_eq!(web.shape.as_deref(), Some("STANDARD"));
        assert_eq!(web.variant.as_deref(), Some("GPU"));
        assert_eq!(web.status.as_deref(), Some("Web (não vinculada)"));

        let local = &snap.sessions[1];
        assert_eq!(local.name, "colab-llm");
        assert_eq!(local.endpoint, "m-s-xyz789");
        assert!(!local.is_external);
        assert_eq!(local.gpu.as_deref(), Some("A100"));
        assert_eq!(local.shape.as_deref(), Some("HIGH_RAM"));
        assert_eq!(local.status.as_deref(), Some("IDLE"));
    }

    #[test]
    fn builds_valid_adopted_session_entry_for_gpu_and_cpu() {
        let gpu_entry = build_adopted_session_entry(
            "colab-llm",
            "m-s-abc123",
            Some("G4"),
            Some("STANDARD"),
            Some("GPU"),
        );
        assert_eq!(gpu_entry["name"], "colab-llm");
        assert_eq!(gpu_entry["endpoint"], "m-s-abc123");
        assert_eq!(gpu_entry["accelerator"], "G4");
        assert_eq!(gpu_entry["machine_shape"], "STANDARD");
        assert_eq!(gpu_entry["variant"], "GPU");
        assert_eq!(gpu_entry["token"], "");
        assert!(gpu_entry["token_expires_at"].is_null());

        let cpu_entry = build_adopted_session_entry("cpu1", "m-s-cpu1", Some("CPU"), None, None);
        assert_eq!(cpu_entry["accelerator"], "NONE");
        assert_eq!(cpu_entry["variant"], "DEFAULT");
    }

    #[cfg(unix)]
    #[test]
    fn adopt_python_script_updates_sessions_json_cleanly() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("colab_adopt_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = build_adopted_session_entry(
            "colab-web",
            "m-s-ep1",
            Some("A100"),
            Some("high-mem"),
            Some("GPU"),
        );
        let script = build_wsl_adopt_sessions_script("colab-web", &entry);
        assert!(!script.contains('\n'));
        let out = std::process::Command::new("bash")
            .args(["-lc", &script])
            .env("HOME", &dir)
            .output()
            .expect("run python3 adopt script");
        assert!(
            out.status.success(),
            "adopt script failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let sessions_path = dir.join(".config/colab-cli/sessions.json");
        let mode = std::fs::metadata(&sessions_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        let parsed: Value =
            serde_json::from_str(&std::fs::read_to_string(&sessions_path).unwrap()).unwrap();
        assert_eq!(parsed["colab-web"]["endpoint"], "m-s-ep1");
        assert_eq!(parsed["colab-web"]["machine_shape"], "HIGH_RAM");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
