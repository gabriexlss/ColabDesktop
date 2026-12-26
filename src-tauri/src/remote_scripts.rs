use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::Serialize;

use crate::models::{EngineType, KvCacheType};

#[derive(Debug, Clone)]
pub struct ProvisionParams {
    pub session_name: String,
    pub engine: EngineType,
    pub model_id: String,
    pub ctx_size: u32,
    pub kv_cache_type: KvCacheType,
    pub lora_url: String,
    pub port: u16,
    pub tailscale_authkey: Option<String>,
    pub hf_token: Option<String>,
}

#[derive(Debug, Serialize)]
struct EmbeddedScriptConfig {
    session_name: String,
    engine: String,
    model_id: String,
    ctx_size: u32,
    kv_cache_type: String,
    lora_url: String,
    port: u16,
    is_hotswap: bool,
    tailscale_authkey_b64: String,
    hf_token_b64: String,
}

/// Strips `https://huggingface.co/`, `http://huggingface.co/`, and `hf.co/` prefixes.
pub fn normalize_model_id(raw: &str) -> String {
    let mut cleaned = raw.trim().to_string();
    for prefix in [
        "https://huggingface.co/",
        "http://huggingface.co/",
        "https://hf.co/",
        "http://hf.co/",
        "hf.co/",
    ] {
        if cleaned.to_lowercase().starts_with(prefix) {
            cleaned = cleaned[prefix.len()..].to_string();
            break;
        }
    }
    cleaned.trim_matches('/').to_string()
}

#[cfg(test)]
pub fn build_llama_server_args(
    model_id: &str,
    ctx_size: u32,
    kv_cache_type: KvCacheType,
    lora_path: Option<&str>,
    port: u16,
) -> Vec<String> {
    let normalized = normalize_model_id(model_id);
    let mut args = vec![
        "-hf".to_string(),
        normalized,
        "--jinja".to_string(),
        "-ngl".to_string(),
        "99".to_string(),
        "--flash-attn".to_string(),
        "on".to_string(),
        "-c".to_string(),
        ctx_size.to_string(),
    ];

    if kv_cache_type != KvCacheType::F16 {
        let kv = kv_cache_type.as_cli_value().to_string();
        args.push("-ctk".to_string());
        args.push(kv.clone());
        args.push("-ctv".to_string());
        args.push(kv);
    }

    if let Some(lora) = lora_path.filter(|s| !s.trim().is_empty()) {
        args.push("--lora".to_string());
        args.push(lora.trim().to_string());
    }

    args.push("--host".to_string());
    args.push("0.0.0.0".to_string());
    args.push("--port".to_string());
    args.push(port.to_string());
    args
}

#[cfg(test)]
pub fn build_vllm_args(model_id: &str, ctx_size: u32, port: u16) -> Vec<String> {
    vec![
        "serve".to_string(),
        normalize_model_id(model_id),
        "--host".to_string(),
        "0.0.0.0".to_string(),
        "--port".to_string(),
        port.to_string(),
        "--max-model-len".to_string(),
        ctx_size.to_string(),
        "--gpu-memory-utilization".to_string(),
        "0.92".to_string(),
    ]
}

pub fn build_provision_script(params: &ProvisionParams) -> String {
    render_script(params, false)
}

pub fn build_hotswap_script(params: &ProvisionParams) -> String {
    render_script(params, true)
}

fn render_script(params: &ProvisionParams, is_hotswap: bool) -> String {
    let cfg = EmbeddedScriptConfig {
        session_name: params.session_name.trim().to_string(),
        engine: params.engine.as_str().to_string(),
        model_id: normalize_model_id(&params.model_id),
        ctx_size: params.ctx_size.max(512),
        kv_cache_type: params.kv_cache_type.as_cli_value().to_string(),
        lora_url: params.lora_url.trim().to_string(),
        port: params.port,
        is_hotswap,
        tailscale_authkey_b64: params
            .tailscale_authkey
            .as_deref()
            .map(|s| BASE64.encode(s.trim().as_bytes()))
            .unwrap_or_default(),
        hf_token_b64: params
            .hf_token
            .as_deref()
            .map(|s| BASE64.encode(s.trim().as_bytes()))
            .unwrap_or_default(),
    };

    let cfg_json = serde_json::to_string(&cfg).expect("serialize script config");
    let cfg_b64 = BASE64.encode(cfg_json.as_bytes());

    format!(
        r#"import base64
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

CFG = json.loads(base64.b64decode("{cfg_b64}").decode("utf-8"))
TS_KEY = base64.b64decode(CFG["tailscale_authkey_b64"]).decode("utf-8") if CFG["tailscale_authkey_b64"] else ""
HF_TOKEN = base64.b64decode(CFG["hf_token_b64"]).decode("utf-8") if CFG["hf_token_b64"] else ""
PORT = int(CFG["port"])
ENGINE = CFG["engine"]
MODEL_ID = CFG["model_id"]
CTX_SIZE = int(CFG["ctx_size"])
KV_CACHE = CFG["kv_cache_type"]
LORA_URL = CFG["lora_url"]
SESSION = CFG["session_name"]
IS_HOTSWAP = bool(CFG["is_hotswap"])
LOG_FILE = Path("/tmp/llm_server.log")
PID_FILE = Path("/tmp/llm_server.pid")
TS_SOCK = "/var/run/tailscale/tailscaled.sock"
TS_STATE = "/var/lib/tailscale/tailscaled.state"

def emit(tag, msg):
    print(f"[{{tag}}] {{msg}}", flush=True)

def run_cmd(cmd, check=False, env=None, capture=True):
    return subprocess.run(
        cmd,
        shell=isinstance(cmd, str),
        text=True,
        capture_output=capture,
        check=check,
        env=env,
    )

def read_gpu_meta():
    meta = {{
        "gpu_name": "GPU desconhecida",
        "cuda_version": None,
        "vram_used_gb": None,
        "vram_total_gb": None,
        "disk_summary": None,
    }}
    smi = run_cmd([
        "nvidia-smi",
        "--query-gpu=name,memory.used,memory.total",
        "--format=csv,noheader,nounits",
    ])
    if smi.returncode == 0 and smi.stdout.strip():
        parts = [p.strip() for p in smi.stdout.strip().splitlines()[0].split(",")]
        if len(parts) >= 3:
            meta["gpu_name"] = parts[0]
            try:
                meta["vram_used_gb"] = round(float(parts[1]) / 1024.0, 2)
                meta["vram_total_gb"] = round(float(parts[2]) / 1024.0, 2)
            except ValueError:
                pass
    full_smi = run_cmd(["nvidia-smi"])
    if full_smi.returncode == 0:
        m = re.search(r"CUDA Version:\s*([0-9.]+)", full_smi.stdout)
        if m:
            meta["cuda_version"] = m.group(1)
    df = run_cmd(["df", "-h", "/", "/content"])
    if df.returncode == 0:
        lines = [ln for ln in df.stdout.strip().splitlines() if ln.strip()]
        if len(lines) >= 2:
            meta["disk_summary"] = " | ".join(lines[1:])
    return meta

def report_hardware():
    meta = read_gpu_meta()
    cuda_txt = f" (CUDA {{meta['cuda_version']}})" if meta["cuda_version"] else ""
    vram_txt = ""
    if meta["vram_used_gb"] is not None and meta["vram_total_gb"] is not None:
        vram_txt = f" — VRAM {{meta['vram_used_gb']:.1f}} / {{meta['vram_total_gb']:.1f}} GB"
    emit("gpu", f"{{meta['gpu_name']}}{{cuda_txt}}{{vram_txt}}")
    if meta["disk_summary"]:
        emit("disk", meta["disk_summary"])
    print("[BRIDGE_META] " + json.dumps(meta), flush=True)
    return meta

def ts_cmd(args):
    return ["tailscale", f"--socket={{TS_SOCK}}"] + args

def get_tailscale_ip():
    if not shutil.which("tailscale"):
        return None
    r = run_cmd(ts_cmd(["ip", "-4"]))
    if r.returncode == 0:
        for line in r.stdout.splitlines():
            ip = line.strip()
            if re.match(r"^100\.\d+\.\d+\.\d+$", ip):
                return ip
    return None

def ensure_tailscale():
    existing = get_tailscale_ip()
    if existing:
        emit("tailscale", f"Túnel privado já ativo em {{existing}}")
        return existing

    if not shutil.which("tailscale") or not shutil.which("tailscaled"):
        emit("tailscale", "Instalando Tailscale na VM...")
        r = run_cmd("curl -fsSL https://tailscale.com/install.sh | sh")
        if r.returncode != 0:
            emit("tailscale", f"Erro ao instalar Tailscale: {{r.stderr.strip()}}")
            sys.exit(1)

    os.makedirs("/var/run/tailscale", exist_ok=True)
    os.makedirs("/var/lib/tailscale", exist_ok=True)

    if run_cmd(["pgrep", "-x", "tailscaled"]).returncode != 0:
        has_tun = Path("/dev/net/tun").exists()
        mode_args = [] if has_tun else ["--tun=userspace-networking"]
        mode_label = "kernel TUN" if has_tun else "userspace-networking"
        emit("tailscale", f"Iniciando tailscaled ({{mode_label}})...")
        with open("/tmp/tailscaled.log", "ab") as tlog:
            subprocess.Popen(
                ["tailscaled", f"--state={{TS_STATE}}", f"--socket={{TS_SOCK}}"] + mode_args,
                stdout=tlog,
                stderr=tlog,
                start_new_session=True,
            )
        time.sleep(2)

    if not TS_KEY:
        emit("tailscale", "ERRO: TAILSCALE_AUTHKEY não configurada no ColabDesktop.")
        sys.exit(1)

    safe_host = "colab-" + re.sub(r"[^a-zA-Z0-9-]", "-", SESSION.lower()).strip("-")[:40]
    if not safe_host or safe_host == "colab-":
        safe_host = "colab-desktop-vm"

    emit("tailscale", f"Conectando VM à tailnet como {{safe_host}}...")
    up = run_cmd(ts_cmd([
        "up",
        f"--authkey={{TS_KEY}}",
        f"--hostname={{safe_host}}",
        "--accept-dns=false",
        "--reset",
    ]))
    if up.returncode != 0:
        err_msg = (up.stderr or up.stdout).strip().replace(TS_KEY, "***")
        emit("tailscale", f"Falha em tailscale up: {{err_msg}}")
        sys.exit(1)

    for _ in range(15):
        ip = get_tailscale_ip()
        if ip:
            emit("tailscale", f"Túnel privado ativo em {{ip}}")
            return ip
        time.sleep(1)

    emit("tailscale", "ERRO: não foi possível obter o IP 100.x.x.x do Tailscale.")
    sys.exit(1)

def stop_previous_server():
    emit("server", "Encerrando processo anterior de inferência (se ativo)...")
    if PID_FILE.exists():
        try:
            pid = int(PID_FILE.read_text().strip())
            run_cmd(["kill", "-TERM", str(pid)])
            time.sleep(2)
            run_cmd(["kill", "-KILL", str(pid)])
        except Exception:
            pass
        PID_FILE.unlink(missing_ok=True)
    run_cmd(["pkill", "-f", "llama-server"])
    run_cmd(["pkill", "-f", "vllm serve"])
    time.sleep(3)
    meta = read_gpu_meta()
    if meta["vram_used_gb"] is not None and meta["vram_total_gb"] is not None:
        emit("gpu", f"VRAM após limpeza: {{meta['vram_used_gb']:.1f}} / {{meta['vram_total_gb']:.1f}} GB")

def download_lora():
    if not LORA_URL:
        return None
    lora_dir = Path("/content/loras")
    lora_dir.mkdir(parents=True, exist_ok=True)
    fname = LORA_URL.split("?")[0].rstrip("/").split("/")[-1] or "adapter.gguf"
    dest = lora_dir / fname
    if not dest.exists():
        emit("hf", f"Baixando LoRA {{fname}}...")
        cmd = ["curl", "-fsSL", "-L", "-o", str(dest)]
        if HF_TOKEN and "huggingface.co" in LORA_URL:
            cmd += ["-H", f"Authorization: Bearer {{HF_TOKEN}}"]
        cmd.append(LORA_URL)
        r = run_cmd(cmd)
        if r.returncode != 0:
            emit("hf", f"ERRO ao baixar LoRA: {{r.stderr.strip()}}")
            sys.exit(1)
    emit("hf", f"LoRA pronto em {{dest}}")
    return str(dest)

def ensure_llama_server():
    install_dir = Path("/opt/llama.cpp")
    install_dir.mkdir(parents=True, exist_ok=True)
    for candidate in [install_dir / "llama-server", install_dir / "build/bin/llama-server"]:
        if candidate.exists() and os.access(candidate, os.X_OK):
            test = run_cmd([str(candidate), "--version"])
            if test.returncode == 0:
                emit("llama.cpp", f"Reutilizando binário em {{candidate}}")
                return str(candidate)

    emit("llama.cpp", "Buscando release pré-compilada CUDA do ggml-org/llama.cpp...")
    try:
        req = urllib.request.Request(
            "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest",
            headers={{"User-Agent": "ColabDesktop/0.1"}},
        )
        with urllib.request.urlopen(req, timeout=20) as resp:
            release = json.loads(resp.read().decode("utf-8"))
        assets = release.get("assets", [])
        chosen = None
        for a in assets:
            name = a.get("name", "").lower()
            if "ubuntu" in name and "x64" in name and "cuda" in name and name.endswith(".tar.gz"):
                chosen = a
                break
        if not chosen:
            for a in assets:
                name = a.get("name", "").lower()
                if "ubuntu" in name and "x64" in name and ("vulkan" not in name) and name.endswith(".tar.gz"):
                    chosen = a
                    break
        if chosen:
            tar_path = "/tmp/llama_cpp_release.tar.gz"
            emit("llama.cpp", f"Baixando {{chosen['name']}}...")
            dl = run_cmd(["curl", "-fsSL", "-L", "-o", tar_path, chosen["browser_download_url"]])
            if dl.returncode == 0:
                run_cmd(["tar", "-xzf", tar_path, "-C", str(install_dir)])
                found = run_cmd(["find", str(install_dir), "-name", "llama-server", "-type", "f"])
                if found.returncode == 0 and found.stdout.strip():
                    bin_path = found.stdout.strip().splitlines()[0]
                    run_cmd(["chmod", "+x", bin_path])
                    env = os.environ.copy()
                    lib_dir = str(Path(bin_path).parent)
                    env["LD_LIBRARY_PATH"] = lib_dir + ":" + env.get("LD_LIBRARY_PATH", "")
                    if run_cmd([bin_path, "--version"], env=env).returncode == 0:
                        emit("llama.cpp", f"Binário pré-compilado pronto: {{bin_path}}")
                        return bin_path
    except Exception as exc:
        emit("llama.cpp", f"Download pré-compilado falhou ({{exc}}); tentando fallback CMake...")

    emit("llama.cpp", "Compilando llama-server com CUDA (-DGGML_CUDA=ON)...")
    src_dir = Path("/content/llama.cpp-src")
    if not src_dir.exists():
        run_cmd(["git", "clone", "--depth=1", "https://github.com/ggml-org/llama.cpp.git", str(src_dir)], check=True)
    run_cmd([
        "cmake", "-S", str(src_dir), "-B", str(src_dir / "build"),
        "-DGGML_CUDA=ON", "-DLLAMA_CURL=ON", "-DCMAKE_BUILD_TYPE=Release",
    ], check=True)
    nproc = os.cpu_count() or 4
    run_cmd([
        "cmake", "--build", str(src_dir / "build"),
        "--target", "llama-server", "-j", str(nproc),
    ], check=True)
    built = src_dir / "build/bin/llama-server"
    shutil.copy2(built, install_dir / "llama-server")
    run_cmd(["chmod", "+x", str(install_dir / "llama-server")])
    return str(install_dir / "llama-server")

def ensure_vllm():
    vllm_bin = Path("/opt/vllm-env/bin/vllm")
    if vllm_bin.exists():
        emit("vLLM", f"Reutilizando ambiente vLLM em /opt/vllm-env")
        return str(vllm_bin)

    if not shutil.which("uv"):
        emit("vLLM", "Instalando uv...")
        r = run_cmd("curl -LsSf https://astral.sh/uv/install.sh | sh")
        if r.returncode != 0:
            emit("vLLM", f"ERRO ao instalar uv: {{r.stderr.strip()}}")
            sys.exit(1)
        os.environ["PATH"] = f"{{Path.home() / '.local/bin'}}:" + os.environ.get("PATH", "")

    emit("vLLM", "Criando venv e instalando vLLM com uv (pode levar 2–4 min na 1ª vez)...")
    run_cmd(["uv", "venv", "/opt/vllm-env"], check=True)
    run_cmd(["uv", "pip", "install", "--python", "/opt/vllm-env/bin/python", "vllm"], check=True)
    return str(vllm_bin)

def launch_server():
    env = os.environ.copy()
    if HF_TOKEN:
        env["HF_TOKEN"] = HF_TOKEN
        env["HUGGING_FACE_HUB_TOKEN"] = HF_TOKEN

    if ENGINE == "llama-server":
        bin_path = ensure_llama_server()
        lib_dir = str(Path(bin_path).parent)
        env["LD_LIBRARY_PATH"] = lib_dir + ":" + env.get("LD_LIBRARY_PATH", "")
        lora_path = download_lora()
        cmd = [
            bin_path,
            "-hf", MODEL_ID,
            "--jinja",
            "-ngl", "99",
            "--flash-attn", "on",
            "-c", str(CTX_SIZE),
        ]
        if KV_CACHE != "f16":
            cmd += ["-ctk", KV_CACHE, "-ctv", KV_CACHE]
        if lora_path:
            cmd += ["--lora", lora_path]
        cmd += ["--host", "0.0.0.0", "--port", str(PORT)]
        emit("llama.cpp", f"Subindo llama-server com modelo {{MODEL_ID}} (ctx {{CTX_SIZE}}, KV {{KV_CACHE}})...")
    else:
        vllm_bin = ensure_vllm()
        cmd = [
            vllm_bin,
            "serve", MODEL_ID,
            "--host", "0.0.0.0",
            "--port", str(PORT),
            "--max-model-len", str(CTX_SIZE),
            "--gpu-memory-utilization", "0.92",
        ]
        emit("vLLM", f"Subindo vLLM com modelo {{MODEL_ID}} (max-model-len {{CTX_SIZE}})...")

    LOG_FILE.write_text("", encoding="utf-8")
    log_fh = open(LOG_FILE, "ab")
    proc = subprocess.Popen(
        cmd,
        stdout=log_fh,
        stderr=subprocess.STDOUT,
        env=env,
        start_new_session=True,
    )
    PID_FILE.write_text(str(proc.pid), encoding="utf-8")
    emit("server", f"Processo iniciado (PID {{proc.pid}}). Log em {{LOG_FILE}}")
    return proc

def wait_for_health(proc, ts_ip):
    health_url = f"http://127.0.0.1:{{PORT}}/v1/models"
    offset = 0
    deadline = time.time() + 1800
    engine_tag = "llama.cpp" if ENGINE == "llama-server" else "vLLM"

    while time.time() < deadline:
        if LOG_FILE.exists():
            with open(LOG_FILE, "r", encoding="utf-8", errors="replace") as f:
                f.seek(offset)
                chunk = f.read()
                offset = f.tell()
            for line in chunk.splitlines():
                stripped = line.strip()
                if stripped:
                    if HF_TOKEN:
                        stripped = stripped.replace(HF_TOKEN, "***")
                    emit(engine_tag, stripped[:400])

        try:
            with urllib.request.urlopen(health_url, timeout=3) as resp:
                if resp.status == 200:
                    endpoint = f"http://{{ts_ip}}:{{PORT}}/v1"
                    meta = read_gpu_meta()
                    emit("health", f"GET {{health_url}} -> 200 OK")
                    emit("server", f"API OpenAI pronta em {{endpoint}}")
                    payload = {{
                        "endpoint_url": endpoint,
                        "tailscale_ip": ts_ip,
                        "port": PORT,
                        "model_id": MODEL_ID,
                        "engine": ENGINE,
                        "gpu_name": meta["gpu_name"],
                        "vram_used_gb": meta["vram_used_gb"],
                        "vram_total_gb": meta["vram_total_gb"],
                    }}
                    print("[BRIDGE_READY] " + json.dumps(payload), flush=True)
                    return
        except (urllib.error.URLError, TimeoutError, OSError):
            pass

        if proc.poll() is not None:
            emit("server", f"ERRO: processo encerrou prematuramente (código {{proc.returncode}}).")
            sys.exit(1)

        time.sleep(2)

    emit("health", "ERRO: timeout aguardando /v1/models responder 200 OK.")
    sys.exit(1)

def main():
    if IS_HOTSWAP:
        emit("server", "Iniciando troca de modelo na mesma VM (hot-swap)...")
        stop_previous_server()
        report_hardware()
    else:
        report_hardware()
        stop_previous_server()

    ts_ip = ensure_tailscale()
    proc = launch_server()
    wait_for_health(proc, ts_ip)

if __name__ == "__main__":
    main()
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_huggingface_prefixes() {
        assert_eq!(
            normalize_model_id("hf.co/AtomicChat/Qwen4-35B-A3B-GGUF:Q8_0"),
            "AtomicChat/Qwen4-35B-A3B-GGUF:Q8_0"
        );
        assert_eq!(
            normalize_model_id("https://huggingface.co/NousResearch/Hermes-4-70B-GGUF:Q6_K/"),
            "NousResearch/Hermes-4-70B-GGUF:Q6_K"
        );
        assert_eq!(
            normalize_model_id("google/gemma-4-31b-it-FP8"),
            "google/gemma-4-31b-it-FP8"
        );
    }

    #[test]
    fn llama_server_args_omit_kv_flags_for_f16_and_include_lora_when_set() {
        let f16_args =
            build_llama_server_args("hf.co/org/model:Q8_0", 32768, KvCacheType::F16, None, 8080);
        assert!(!f16_args.contains(&"-ctk".to_string()));
        assert!(!f16_args.contains(&"-ctv".to_string()));
        assert!(!f16_args.contains(&"--lora".to_string()));
        assert!(f16_args.contains(&"org/model:Q8_0".to_string()));
        assert!(f16_args.contains(&"--jinja".to_string()));
        assert!(f16_args.contains(&"-ngl".to_string()));
        assert!(f16_args.contains(&"99".to_string()));
        assert!(f16_args.contains(&"--flash-attn".to_string()));

        let q8_args = build_llama_server_args(
            "org/model:Q6_K",
            65536,
            KvCacheType::Q8_0,
            Some("/content/loras/test.gguf"),
            9000,
        );
        assert!(q8_args.contains(&"-ctk".to_string()));
        assert!(q8_args.contains(&"-ctv".to_string()));
        assert!(q8_args.contains(&"q8_0".to_string()));
        assert!(q8_args.contains(&"--lora".to_string()));
        assert!(q8_args.contains(&"9000".to_string()));
    }

    #[test]
    fn vllm_args_include_memory_utilization() {
        let args = build_vllm_args(
            "https://huggingface.co/google/gemma-4-31b-it-FP8",
            32768,
            8080,
        );
        assert_eq!(
            args,
            vec![
                "serve",
                "google/gemma-4-31b-it-FP8",
                "--host",
                "0.0.0.0",
                "--port",
                "8080",
                "--max-model-len",
                "32768",
                "--gpu-memory-utilization",
                "0.92"
            ]
        );
    }

    #[test]
    fn generated_scripts_do_not_expose_raw_secrets() {
        let params = ProvisionParams {
            session_name: "colab-llm".to_string(),
            engine: EngineType::LlamaServer,
            model_id: "hf.co/AtomicChat/Qwen4-35B-A3B-GGUF:Q8_0".to_string(),
            ctx_size: 32768,
            kv_cache_type: KvCacheType::Q8_0,
            lora_url: String::new(),
            port: 8080,
            tailscale_authkey: Some("tskey-auth-supersecret-9999".to_string()),
            hf_token: Some("hf_supersecret_token".to_string()),
        };
        let provision = build_provision_script(&params);
        let hotswap = build_hotswap_script(&params);
        assert!(!provision.contains("tskey-auth-supersecret-9999"));
        assert!(!provision.contains("hf_supersecret_token"));
        assert!(provision.contains("[BRIDGE_META]"));
        assert!(provision.contains("[BRIDGE_READY]"));
        assert!(hotswap.contains("IS_HOTSWAP"));
    }
}
