use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::json;
use tauri::ipc::Channel;
use tauri::State;

use crate::colab_runner::{
    emit_log, normalize_colab_path, parse_colab_sessions, parse_colab_usage, ColabRunner,
};
use crate::config::{resolve_app_config_dir, ConfigStore};
use crate::models::{
    AdoptSessionRequest, AppSettings, BridgeEvent, ColabUsageInfo, EnvironmentInfo, HotSwapRequest,
    ModelPreset, SaveSettingsRequest, SessionPhase, SessionsSnapshot, SettingsView,
    StartSessionRequest, TestApiRequest, TestApiResult,
};
use crate::remote_scripts::{
    build_hotswap_script, build_provision_script, normalize_model_id, ProvisionParams,
};
use crate::secrets::{mask_secret, SecretStore};

pub struct AppState {
    pub active_cancel: Mutex<Option<Arc<AtomicBool>>>,
    pub http_client: reqwest::Client,
}

impl AppState {
    pub fn new() -> Self {
        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            active_cancel: Mutex::new(None),
            http_client,
        }
    }

    fn start_operation(&self) -> Arc<AtomicBool> {
        let token = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.active_cancel.lock() {
            if let Some(prev) = guard.take() {
                prev.store(true, Ordering::SeqCst);
            }
            *guard = Some(Arc::clone(&token));
        }
        token
    }

    fn cancel_active(&self) {
        if let Ok(guard) = self.active_cancel.lock() {
            if let Some(token) = guard.as_ref() {
                token.store(true, Ordering::SeqCst);
            }
        }
    }

    fn finish_operation(&self) {
        if let Ok(mut guard) = self.active_cancel.lock() {
            *guard = None;
        }
    }
}

fn load_runner() -> (ColabRunner, AppSettings) {
    let cfg_dir = resolve_app_config_dir();
    let cfg = ConfigStore::new(&cfg_dir).load_settings();
    let runner = ColabRunner::new(
        Some(cfg.colab_binary_path.clone()),
        Some(cfg.wsl_distro.clone()),
    );
    (runner, cfg)
}

fn build_settings_view() -> SettingsView {
    let cfg_dir = resolve_app_config_dir();
    let settings = ConfigStore::new(&cfg_dir).load_settings();
    let secrets = SecretStore::new(&cfg_dir);
    let ts = secrets.get_tailscale_key();
    let hf = secrets.get_hf_token();
    let backend = if ts.value.is_some() {
        ts.backend.clone()
    } else if hf.value.is_some() {
        hf.backend.clone()
    } else {
        secrets.active_backend_label()
    };

    SettingsView {
        colab_binary_path: settings.colab_binary_path,
        wsl_distro: settings.wsl_distro,
        default_session_name: settings.default_session_name,
        has_tailscale_key: ts.value.is_some(),
        tailscale_key_preview: ts.value.as_deref().map(mask_secret),
        has_hf_token: hf.value.is_some(),
        hf_token_preview: hf.value.as_deref().map(mask_secret),
        secret_storage_backend: backend,
    }
}

#[tauri::command]
pub async fn get_environment_info() -> Result<EnvironmentInfo, String> {
    let (runner, _) = load_runner();
    Ok(runner.detect_environment().await)
}

#[tauri::command]
pub async fn get_settings() -> Result<SettingsView, String> {
    Ok(build_settings_view())
}

#[tauri::command]
pub async fn save_settings(payload: SaveSettingsRequest) -> Result<SettingsView, String> {
    let cfg_dir = resolve_app_config_dir();
    let settings = AppSettings {
        colab_binary_path: normalize_colab_path(&payload.colab_binary_path),
        wsl_distro: payload.wsl_distro.trim().to_string(),
        default_session_name: {
            let trimmed = payload.default_session_name.trim();
            if trimmed.is_empty() {
                "colab-llm".to_string()
            } else {
                trimmed.to_string()
            }
        },
    };
    ConfigStore::new(&cfg_dir).save_settings(&settings)?;

    let secrets = SecretStore::new(&cfg_dir);
    if payload.clear_tailscale_key {
        secrets.clear_tailscale_key()?;
    } else if let Some(key) = payload.tailscale_authkey.as_deref() {
        if !key.trim().is_empty() {
            secrets.set_tailscale_key(key)?;
        }
    }

    if payload.clear_hf_token {
        secrets.clear_hf_token()?;
    } else if let Some(tok) = payload.hf_token.as_deref() {
        if !tok.trim().is_empty() {
            secrets.set_hf_token(tok)?;
        }
    }

    Ok(build_settings_view())
}

#[tauri::command]
pub async fn get_presets() -> Result<Vec<ModelPreset>, String> {
    let cfg_dir = resolve_app_config_dir();
    Ok(ConfigStore::new(&cfg_dir).load_presets())
}

#[tauri::command]
pub async fn save_presets(presets: Vec<ModelPreset>) -> Result<Vec<ModelPreset>, String> {
    let cfg_dir = resolve_app_config_dir();
    ConfigStore::new(&cfg_dir).save_presets(&presets)?;
    Ok(presets)
}

#[tauri::command]
pub async fn fetch_colab_usage() -> Result<ColabUsageInfo, String> {
    let (runner, _) = load_runner();
    let out = runner.run_capture(&["usage".to_string()]).await?;
    if out.exit_code != 0 {
        let err = if out.stderr.trim().is_empty() {
            out.stdout.trim()
        } else {
            out.stderr.trim()
        };
        return Err(format!("colab usage falhou ({}): {err}", out.exit_code));
    }
    Ok(parse_colab_usage(&format!(
        "{}\n{}",
        out.stdout, out.stderr
    )))
}

#[tauri::command]
pub async fn fetch_colab_sessions() -> Result<SessionsSnapshot, String> {
    let (runner, _) = load_runner();
    let sessions_out = runner.run_capture(&["sessions".to_string()]).await?;
    let status_out = runner.run_capture(&["status".to_string()]).await?;

    if sessions_out.exit_code != 0 && status_out.exit_code != 0 {
        return Err(format!(
            "Falha ao listar sessões: {}",
            sessions_out.stderr.trim()
        ));
    }

    Ok(parse_colab_sessions(
        &sessions_out.stdout,
        &status_out.stdout,
    ))
}

#[tauri::command]
pub async fn adopt_colab_session(req: AdoptSessionRequest) -> Result<SessionsSnapshot, String> {
    let (runner, _) = load_runner();
    runner
        .adopt_session(
            &req.endpoint,
            &req.session_name,
            req.gpu.as_deref(),
            req.shape.as_deref(),
            req.variant.as_deref(),
        )
        .await?;
    fetch_colab_sessions().await
}

#[tauri::command]
pub async fn start_vm_and_serve(
    state: State<'_, AppState>,
    req: StartSessionRequest,
    on_event: Channel<BridgeEvent>,
) -> Result<(), String> {
    let session = req.session_name.trim().to_string();
    if session.is_empty() {
        return Err("Informe um nome de sessão válido.".to_string());
    }
    let model = normalize_model_id(&req.model_id);
    if model.is_empty() {
        return Err("Informe o MODEL_ID do Hugging Face.".to_string());
    }

    let cfg_dir = resolve_app_config_dir();
    let secrets = SecretStore::new(&cfg_dir);
    let ts_key = secrets.get_tailscale_key().value.ok_or_else(|| {
        "TAILSCALE_AUTHKEY não configurada. Abra as Configurações e salve sua chave do Tailscale."
            .to_string()
    })?;
    let hf_token = secrets.get_hf_token().value;
    let secrets_to_redact = collect_redaction_list(&ts_key, hf_token.as_deref());

    let (runner, _) = load_runner();
    let cancel = state.start_operation();

    let result = async {
        if !req.reuse_existing_vm {
            let _ = on_event.send(BridgeEvent::Phase {
                phase: SessionPhase::Allocating,
                detail: format!("Alocando {} na sessão '{session}'", req.gpu.display_label()),
            });
            let mut new_args = vec!["new".to_string(), "-s".to_string(), session.clone()];
            for flag in req.gpu.colab_cli_args() {
                new_args.push(flag.to_string());
            }
            emit_log(
                &on_event,
                "colab",
                "info",
                format!("Executando: colab {}", new_args.join(" ")),
            );

            let new_out = runner
                .run_streaming(&new_args, &on_event, &cancel, &secrets_to_redact)
                .await?;
            if new_out.exit_code != 0 {
                let msg = if new_out.exit_code == -2 {
                    "Operação cancelada pelo usuário.".to_string()
                } else {
                    format!(
                        "colab new falhou (código {}). Verifique saldo, disponibilidade da GPU ou se a sessão já existe.",
                        new_out.exit_code
                    )
                };
                return Err(msg);
            }
        } else if let Some(ep) = req
            .existing_endpoint
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let _ = on_event.send(BridgeEvent::Phase {
                phase: SessionPhase::Allocating,
                detail: format!("Vinculando sessão existente '{ep}' como '{session}'"),
            });
            emit_log(
                &on_event,
                "colab",
                "info",
                format!(
                    "Vinculando sessão existente '{ep}' como '{session}' e sincronizando token com o Google Colab..."
                ),
            );
            let status_line = runner
                .adopt_session(
                    ep,
                    &session,
                    req.existing_gpu.as_deref(),
                    req.existing_shape.as_deref(),
                    req.existing_variant.as_deref(),
                )
                .await?;
            emit_log(
                &on_event,
                "colab",
                "success",
                format!("Sessão vinculada com sucesso: {status_line}"),
            );
        } else {
            emit_log(
                &on_event,
                "colab",
                "info",
                format!("Reutilizando sessão existente '{session}'..."),
            );
        }

        let _ = on_event.send(BridgeEvent::Phase {
            phase: SessionPhase::Provisioning,
            detail: format!("Provisionando Tailscale e {}", req.engine.as_str()),
        });
        emit_log(
            &on_event,
            "colab",
            "info",
            "Enviando script Python via colab exec (sem abrir SSH extra)..."
                .to_string(),
        );

        let script = build_provision_script(&ProvisionParams {
            session_name: session.clone(),
            engine: req.engine,
            model_id: model.clone(),
            ctx_size: req.ctx_size,
            kv_cache_type: req.kv_cache_type,
            lora_url: req.lora_url.clone(),
            port: req.port,
            tailscale_authkey: Some(ts_key.clone()),
            hf_token: hf_token.clone(),
        });

        let exec_out = runner
            .exec_python_script(&session, &script, &on_event, &cancel, &secrets_to_redact)
            .await?;

        if exec_out.exit_code != 0 {
            let msg = if exec_out.exit_code == -2 {
                "Provisionamento cancelado pelo usuário.".to_string()
            } else {
                format!(
                    "Script de provisionamento encerrou com erro (código {}).",
                    exec_out.exit_code
                )
            };
            return Err(msg);
        }

        if !exec_out.ready_emitted {
            return Err("Script concluiu sem sinalizar [BRIDGE_READY]. Verifique os logs acima.".to_string());
        }

        Ok(())
    }
    .await;

    state.finish_operation();

    if let Err(err) = result {
        let _ = on_event.send(BridgeEvent::Phase {
            phase: SessionPhase::Error,
            detail: err.clone(),
        });
        let _ = on_event.send(BridgeEvent::Error {
            message: err.clone(),
        });
        return Err(err);
    }

    Ok(())
}

#[tauri::command]
pub async fn hot_swap_model(
    state: State<'_, AppState>,
    req: HotSwapRequest,
    on_event: Channel<BridgeEvent>,
) -> Result<(), String> {
    let session = req.session_name.trim().to_string();
    if session.is_empty() {
        return Err("Informe a sessão ativa para trocar o modelo.".to_string());
    }
    let model = normalize_model_id(&req.model_id);
    if model.is_empty() {
        return Err("Informe o novo MODEL_ID.".to_string());
    }

    let cfg_dir = resolve_app_config_dir();
    let secrets = SecretStore::new(&cfg_dir);
    let ts_key = secrets.get_tailscale_key().value;
    let hf_token = secrets.get_hf_token().value;
    let secrets_to_redact =
        collect_redaction_list(ts_key.as_deref().unwrap_or(""), hf_token.as_deref());

    let (runner, _) = load_runner();
    let cancel = state.start_operation();

    let _ = on_event.send(BridgeEvent::Phase {
        phase: SessionPhase::Downloading,
        detail: format!("Trocando modelo na sessão '{session}'"),
    });
    emit_log(
        &on_event,
        "server",
        "info",
        format!(
            "Hot-swap iniciado na sessão '{session}' → {model} ({})",
            req.engine.as_str()
        ),
    );

    let script = build_hotswap_script(&ProvisionParams {
        session_name: session.clone(),
        engine: req.engine,
        model_id: model,
        ctx_size: req.ctx_size,
        kv_cache_type: req.kv_cache_type,
        lora_url: req.lora_url,
        port: req.port,
        tailscale_authkey: ts_key,
        hf_token,
    });

    let exec_res = runner
        .exec_python_script(&session, &script, &on_event, &cancel, &secrets_to_redact)
        .await;
    state.finish_operation();

    match exec_res {
        Ok(out) if out.exit_code == 0 && out.ready_emitted => Ok(()),
        Ok(out) => {
            let err = if out.exit_code == -2 {
                "Troca de modelo cancelada pelo usuário.".to_string()
            } else {
                format!("Falha na troca de modelo (código {}).", out.exit_code)
            };
            let _ = on_event.send(BridgeEvent::Phase {
                phase: SessionPhase::Error,
                detail: err.clone(),
            });
            Err(err)
        }
        Err(err) => {
            let _ = on_event.send(BridgeEvent::Phase {
                phase: SessionPhase::Error,
                detail: err.clone(),
            });
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn stop_vm_session(
    state: State<'_, AppState>,
    session_name: Option<String>,
    stop_all: bool,
    on_event: Channel<BridgeEvent>,
) -> Result<(), String> {
    state.cancel_active();

    let (runner, _) = load_runner();
    let _ = on_event.send(BridgeEvent::Phase {
        phase: SessionPhase::Stopping,
        detail: if stop_all {
            "Encerrando todas as sessões Colab".to_string()
        } else {
            format!(
                "Encerrando sessão '{}'",
                session_name.as_deref().unwrap_or("")
            )
        },
    });

    let args = if stop_all {
        vec!["stop".to_string(), "--all".to_string()]
    } else {
        let name = session_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                "Nome da sessão obrigatório para parar uma VM específica.".to_string()
            })?;
        vec!["stop".to_string(), "-s".to_string(), name.to_string()]
    };

    emit_log(
        &on_event,
        "colab",
        "info",
        format!("Executando: colab {}", args.join(" ")),
    );

    let fresh_cancel = Arc::new(AtomicBool::new(false));
    let out = runner
        .run_streaming(&args, &on_event, &fresh_cancel, &[])
        .await?;

    if out.exit_code != 0 {
        let msg = format!("colab stop retornou código {}", out.exit_code);
        let _ = on_event.send(BridgeEvent::Error {
            message: msg.clone(),
        });
        return Err(msg);
    }

    let _ = on_event.send(BridgeEvent::Stopped {
        session_name: session_name.clone(),
        all: stop_all,
    });
    let _ = on_event.send(BridgeEvent::Phase {
        phase: SessionPhase::Offline,
        detail: "Sessão encerrada".to_string(),
    });
    Ok(())
}

#[tauri::command]
pub async fn test_api_endpoint(
    state: State<'_, AppState>,
    req: TestApiRequest,
) -> Result<TestApiResult, String> {
    let base = req.endpoint_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("Endpoint vazio.".to_string());
    }
    let chat_url = format!("{base}/chat/completions");
    let model = req
        .model_hint
        .as_deref()
        .map(normalize_model_id)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".to_string());
    let prompt = req
        .prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Responda em português com uma frase curta confirmando que a API está online.");

    let payload = json!({
        "model": model,
        "messages": [
            { "role": "user", "content": prompt }
        ],
        "max_tokens": 64,
        "temperature": 0.2,
        "stream": false
    });

    let started = Instant::now();
    let resp = state
        .http_client
        .post(&chat_url)
        .json(&payload)
        .send()
        .await;

    let elapsed_ms = started.elapsed().as_millis() as u64;
    let resp = match resp {
        Ok(r) => r,
        Err(e) => {
            return Ok(TestApiResult {
                ok: false,
                status_code: 0,
                model,
                response_text: String::new(),
                latency_ms: elapsed_ms,
                completion_tokens: 0,
                tokens_per_sec: 0.0,
                error: Some(format!("Falha de conexão: {e}")),
            });
        }
    };

    let status = resp.status().as_u16();
    let body_text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&status) {
        return Ok(TestApiResult {
            ok: false,
            status_code: status,
            model,
            response_text: String::new(),
            latency_ms: elapsed_ms,
            completion_tokens: 0,
            tokens_per_sec: 0.0,
            error: Some(format!(
                "HTTP {status}: {}",
                body_text.chars().take(240).collect::<String>()
            )),
        });
    }

    let parsed: serde_json::Value = serde_json::from_str(&body_text).unwrap_or_default();
    let content = parsed["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    let resp_model = parsed["model"].as_str().unwrap_or(&model).to_string();
    let completion_tokens = parsed["usage"]["completion_tokens"]
        .as_u64()
        .map(|v| v as u32)
        .unwrap_or_else(|| content.split_whitespace().count().max(1) as u32);
    let secs = (elapsed_ms as f64 / 1000.0).max(0.05);
    let tps = (completion_tokens as f64 / secs * 10.0).round() / 10.0;

    Ok(TestApiResult {
        ok: true,
        status_code: status,
        model: resp_model,
        response_text: content,
        latency_ms: elapsed_ms,
        completion_tokens,
        tokens_per_sec: tps,
        error: None,
    })
}

fn collect_redaction_list(ts_key: &str, hf_token: Option<&str>) -> Vec<String> {
    let mut list = Vec::new();
    if !ts_key.trim().is_empty() {
        list.push(ts_key.trim().to_string());
    }
    if let Some(tok) = hf_token.filter(|s| !s.trim().is_empty()) {
        list.push(tok.trim().to_string());
    }
    list
}
