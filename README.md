# ColabDesktop

Aplicativo desktop leve e moderno construído em **Tauri v2** (backend Rust + frontend React, TypeScript, Tailwind CSS v4 e shadcn/ui) para provisionar GPUs no **Google Colab** via `google-colab-cli`, conectar a VM à sua rede privada **Tailscale** e servir LLMs grandes com **`llama-server` (`llama.cpp`)** ou **`vLLM`**.

---

## Principais Recursos

- **Compatibilidade Linux/macOS nativo + Windows via WSL 2:** abstraído em `src-tauri/src/colab_runner.rs` (com `CREATE_NO_WINDOW` no Windows para não abrir janelas de console).
- **Streaming real de logs:** usa `tauri::ipc::Channel` para transmitir `stdout` e `stderr` em tempo real sem expor shell arbitrário ao frontend.
- **Ciclo completo do `google-colab-cli`:**
  - `colab usage` (saldo de CCUs e taxa de consumo `cr/h`).
  - `colab sessions` e `colab status` (sessões ativas e GPU alocada).
  - `colab new -s <NOME> --gpu <TIPO>` (`T4`, `L4`, `A100`, `A100 --high-mem` 80GB e `G4` 96GB Blackwell sem `--high-mem`).
  - `colab exec -s <NOME> -f <SCRIPT_TEMP>` para provisionar Tailscale + `llama-server` / `vLLM` (sem abrir sessões SSH extras / evitando `HTTP 429`).
  - `colab stop -s <NOME>` e `colab stop --all` com confirmação visual.
- **Troca de modelo sem derrubar a VM (hot-swap):** encerra apenas o processo `llama-server`/`vLLM`, libera VRAM e sobe outro modelo preservando o túnel Tailscale.
- **Segredos protegidos:** `TAILSCALE_AUTHKEY` e `HF_TOKEN` salvos no **keyring** nativo do SO (com fallback automático para `secrets.json` modo `0600` fora do repositório quando o Secret Service estiver indisponível).
- **Presets editáveis com 1 clique:** já vem com `Qwen4-35B-A3B Q8_0`, `Qwen3.8-27B Q8_0`, `Gemma 4 31B FP8`, `Qwen3-Coder-Next-80B Q6_K` e `Hermes-4-70B Q6_K`.
- **Teste de API sem CORS:** botão **Testar API** dispara `POST /v1/chat/completions` via backend Rust (`reqwest`) e exibe resposta, latência e `tokens/s`.

---

## Estrutura de Pastas

```text
ColabDesktop/
├── .github/workflows/
│   ├── ci.yml                     # CI Linux (Ubuntu 22.04) + Windows x64
│   └── release.yml                # Build e publicação de .deb/.AppImage/.rpm/.msi/.exe
├── index.html
├── package.json
├── pnpm-workspace.yaml
├── vite.config.ts
├── tsconfig.json
├── components.json
├── src/
│   ├── App.tsx
│   ├── main.tsx
│   ├── index.css
│   ├── types/bridge.ts
│   ├── lib/
│   │   ├── utils.ts
│   │   ├── default-presets.ts
│   │   └── tauri.ts
│   ├── hooks/useColabBridge.ts
│   └── components/
│       ├── HeaderBar.tsx
│       ├── VmControlCard.tsx
│       ├── ModelConfigCard.tsx
│       ├── EndpointCard.tsx
│       ├── LiveLogsPanel.tsx
│       ├── SettingsModal.tsx
│       ├── PresetModal.tsx
│       ├── StopVmDialog.tsx
│       └── ui/                    # Componentes shadcn/ui (Radix + CVA)
└── src-tauri/
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── capabilities/default.json
    ├── icons/
    └── src/
        ├── main.rs
        ├── lib.rs
        ├── models.rs
        ├── colab_runner.rs
        ├── remote_scripts.rs
        ├── secrets.rs
        ├── config.rs
        └── commands.rs
```

---

## Como Rodar em Modo Dev

### 1. Linux (Ubuntu / Debian)

```bash
# 1. Dependências do sistema para Tauri v2
sudo apt-get update
sudo apt-get install -y \
  build-essential curl wget file \
  libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libdbus-1-dev pkg-config

# 2. Instalar Rust, Node 22, pnpm e uv (caso ainda não tenha)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
curl -LsSf https://astral.sh/uv/install.sh | sh

# 3. Instalar e autenticar o google-colab-cli
uv tool install google-colab-cli
colab usage   # abre o fluxo OAuth2 uma única vez

# 4. Instalar dependências do projeto e rodar em dev
git clone https://github.com/gabriexlss/ColabDesktop.git
cd ColabDesktop
pnpm install
pnpm tauri dev
```

### 2. Windows 10/11 + WSL 2

No **PowerShell (Administrador)** para preparar WSL 2 e build tools nativas do Windows:

```powershell
# 1. Instalar WSL 2 (caso não tenha)
wsl --install -d Ubuntu-24.04

# 2. Instalar Rust (MSVC), Node.js 22 e pnpm no Windows
winget install Rustlang.Rustup OpenJS.NodeJS.LTS pnpm.pnpm
# Se necessário, instale também "Visual Studio Build Tools" com carga C++ desktop.
```

Dentro do **terminal WSL 2 (Ubuntu-24.04)**:

```bash
curl -LsSf https://astral.sh/uv/install.sh | sh
source "$HOME/.local/bin/env"
uv tool install google-colab-cli
colab usage   # autentica sua conta Google no Colab
```

De volta ao **PowerShell** na pasta do projeto no Windows:

```powershell
git clone https://github.com/gabriexlss/ColabDesktop.git
cd ColabDesktop
pnpm install
pnpm tauri dev
```

Ao abrir o app no Windows, clique no ícone de engrenagem (**Configurações**), selecione a sua distro WSL (`Ubuntu-24.04`) se não for a padrão e salve sua `TAILSCALE_AUTHKEY` (criada em [login.tailscale.com/admin/settings/keys](https://login.tailscale.com/admin/settings/keys), preferencialmente *Reusable* e *Ephemeral*).

---

## CI/CD (GitHub Actions)

- **CI (`.github/workflows/ci.yml`):** executa em todo push/PR para `main` nas plataformas `ubuntu-22.04` e `windows-latest`, rodando `pnpm typecheck`, `pnpm build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` e `pnpm tauri build --no-bundle`.
- **Release (`.github/workflows/release.yml`):**
  - Ao enviar uma tag `v*` (ex.: `git tag v0.1.0 && git push origin v0.1.0`), gera os instaladores **Linux** (`.deb`, `.AppImage`, `.rpm`) e **Windows** (`.msi`, NSIS `-setup.exe`) e publica automaticamente uma *Draft Release* no GitHub.
  - Também pode ser disparado manualmente via **Actions → Release → Run workflow** para baixar os instaladores como *artifacts*.

> **Observação:** Em **Settings → Actions → General → Workflow permissions**, deixe habilitado **Read and write permissions** para permitir que a tag crie a *Draft Release* automaticamente.
