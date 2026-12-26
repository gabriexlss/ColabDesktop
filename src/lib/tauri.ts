import { Channel, invoke } from "@tauri-apps/api/core";
import { DEFAULT_PRESETS } from "@/lib/default-presets";
import type {
  AdoptSessionRequest,
  BridgeEvent,
  ColabUsageInfo,
  EnvironmentInfo,
  HotSwapRequest,
  ModelPreset,
  SaveSettingsRequest,
  SessionsSnapshot,
  SettingsView,
  StartSessionRequest,
  TestApiRequest,
  TestApiResult,
} from "@/types/bridge";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const PREVIEW_SETTINGS_KEY = "colabdesktop.preview.settings";
const PREVIEW_PRESETS_KEY = "colabdesktop.preview.presets";

function readPreviewSettings(): SettingsView {
  try {
    const raw = localStorage.getItem(PREVIEW_SETTINGS_KEY);
    if (raw) return JSON.parse(raw) as SettingsView;
  } catch {
    // ignore storage errors
  }
  return {
    colabBinaryPath: "~/.local/bin/colab",
    wslDistro: "Ubuntu-24.04",
    defaultSessionName: "colab-llm",
    hasTailscaleKey: true,
    tailscaleKeyPreview: "tskey-auth-••••7732",
    hasHfToken: false,
    hfTokenPreview: null,
    secretStorageBackend: "keyring",
  };
}

export async function getEnvironmentInfo(): Promise<EnvironmentInfo> {
  if (!isTauriRuntime()) {
    return {
      os: "linux",
      isWindows: false,
      label: "Preview Web (Linux mock)",
      colabFound: true,
      colabVersion: "0.8.2",
      resolvedBinary: "~/.local/bin/colab",
      wslDistros: ["Ubuntu-24.04", "Ubuntu-22.04", "Debian"],
      activeWslDistro: null,
    };
  }
  return invoke<EnvironmentInfo>("get_environment_info");
}

export async function getSettings(): Promise<SettingsView> {
  if (!isTauriRuntime()) {
    return readPreviewSettings();
  }
  return invoke<SettingsView>("get_settings");
}

export async function saveSettings(
  payload: SaveSettingsRequest,
): Promise<SettingsView> {
  if (!isTauriRuntime()) {
    const prev = readPreviewSettings();
    const next: SettingsView = {
      colabBinaryPath: payload.colabBinaryPath,
      wslDistro: payload.wslDistro,
      defaultSessionName: payload.defaultSessionName || "colab-llm",
      hasTailscaleKey: payload.clearTailscaleKey
        ? false
        : payload.tailscaleAuthkey
          ? true
          : prev.hasTailscaleKey,
      tailscaleKeyPreview: payload.clearTailscaleKey
        ? null
        : payload.tailscaleAuthkey
          ? `tskey-auth-••••${payload.tailscaleAuthkey.slice(-4)}`
          : prev.tailscaleKeyPreview,
      hasHfToken: payload.clearHfToken
        ? false
        : payload.hfToken
          ? true
          : prev.hasHfToken,
      hfTokenPreview: payload.clearHfToken
        ? null
        : payload.hfToken
          ? `hf_••••${payload.hfToken.slice(-4)}`
          : prev.hfTokenPreview,
      secretStorageBackend: prev.secretStorageBackend,
    };
    localStorage.setItem(PREVIEW_SETTINGS_KEY, JSON.stringify(next));
    return next;
  }
  return invoke<SettingsView>("save_settings", { payload });
}

export async function getPresets(): Promise<ModelPreset[]> {
  if (!isTauriRuntime()) {
    try {
      const raw = localStorage.getItem(PREVIEW_PRESETS_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as ModelPreset[];
        if (parsed.length > 0) return parsed;
      }
    } catch {
      // ignore
    }
    return DEFAULT_PRESETS;
  }
  return invoke<ModelPreset[]>("get_presets");
}

export async function savePresets(
  presets: ModelPreset[],
): Promise<ModelPreset[]> {
  if (!isTauriRuntime()) {
    localStorage.setItem(PREVIEW_PRESETS_KEY, JSON.stringify(presets));
    return presets;
  }
  return invoke<ModelPreset[]>("save_presets", { presets });
}

export async function fetchColabUsage(): Promise<ColabUsageInfo> {
  if (!isTauriRuntime()) {
    return {
      balanceCcu: 440.0,
      usageRatePerHr: 4.2,
      activeAssignments: 0,
      rawOutput:
        "Current balance: 440.00 compute units\nUsage rate: 4.2/hr\nActive assignments: 0",
    };
  }
  return invoke<ColabUsageInfo>("fetch_colab_usage");
}

let previewSessions: SessionsSnapshot["sessions"] = [
  {
    name: "?",
    endpoint: "m-s-preview-g4-98x",
    isExternal: true,
    gpu: "G4",
    shape: "STANDARD",
    variant: "GPU",
    status: "Web (não vinculada)",
    rawLine:
      "[?] m-s-preview-g4-98x | Hardware: G4 | Shape: STANDARD | Variant: GPU",
  },
];

export async function fetchColabSessions(): Promise<SessionsSnapshot> {
  if (!isTauriRuntime()) {
    return {
      sessions: previewSessions,
      rawSessionsOutput: previewSessions.map((s) => s.rawLine).join("\n"),
      rawStatusOutput: "Preview mode",
    };
  }
  return invoke<SessionsSnapshot>("fetch_colab_sessions");
}

export async function adoptColabSession(
  req: AdoptSessionRequest,
): Promise<SessionsSnapshot> {
  if (!isTauriRuntime()) {
    previewSessions = [
      {
        name: req.sessionName,
        endpoint: req.endpoint,
        isExternal: false,
        gpu: req.gpu ?? "G4",
        shape: req.shape ?? "STANDARD",
        variant: req.variant ?? "GPU",
        status: "IDLE",
        rawLine: `[${req.sessionName}] ${req.endpoint} | Hardware: ${req.gpu ?? "G4"} | Shape: ${req.shape ?? "STANDARD"} | Variant: ${req.variant ?? "GPU"}`,
      },
    ];
    return fetchColabSessions();
  }
  return invoke<SessionsSnapshot>("adopt_colab_session", { req });
}

export async function startVmAndServe(
  req: StartSessionRequest,
  onEvent: (event: BridgeEvent) => void,
): Promise<void> {
  if (!isTauriRuntime()) {
    const now = () =>
      new Date().toLocaleTimeString("pt-BR", { hour12: false });
    const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
    onEvent({
      event: "phase",
      data: {
        phase: "allocating",
        detail: req.reuseExistingVm
          ? `Conectando à sessão ${req.existingEndpoint ?? req.sessionName}`
          : `Alocando ${req.gpu} (${req.sessionName})`,
      },
    });
    onEvent({
      event: "log",
      data: {
        timestamp: now(),
        source: "colab",
        level: "info",
        message: req.reuseExistingVm
          ? `Preview: conectando à VM existente ${req.existingEndpoint ?? req.sessionName} como '${req.sessionName}'`
          : `Preview: colab new -s ${req.sessionName} --gpu ${req.gpu}`,
      },
    });
    await sleep(600);
    onEvent({
      event: "hardware",
      data: {
        gpuName: "NVIDIA A100-SXM4-40GB",
        cudaVersion: "12.6",
        vramUsedGb: 0.4,
        vramTotalGb: 40.0,
        diskSummary: "/dev/root 112G 42G 70G 38% /",
      },
    });
    onEvent({
      event: "log",
      data: {
        timestamp: now(),
        source: "tailscale",
        level: "success",
        message: "Túnel privado ativo em 100.84.12.5",
      },
    });
    onEvent({
      event: "phase",
      data: { phase: "downloading", detail: `Subindo ${req.modelId}` },
    });
    await sleep(600);
    onEvent({
      event: "ready",
      data: {
        endpointUrl: `http://100.84.12.5:${req.port}/v1`,
        tailscaleIp: "100.84.12.5",
        port: req.port,
        modelId: req.modelId,
        engine: req.engine,
        gpuName: "NVIDIA A100-SXM4-40GB",
        vramUsedGb: 31.4,
        vramTotalGb: 40.0,
      },
    });
    return;
  }
  const channel = new Channel<BridgeEvent>();
  channel.onmessage = onEvent;
  await invoke("start_vm_and_serve", { req, onEvent: channel });
}

export async function hotSwapModel(
  req: HotSwapRequest,
  onEvent: (event: BridgeEvent) => void,
): Promise<void> {
  if (!isTauriRuntime()) {
    const now = () =>
      new Date().toLocaleTimeString("pt-BR", { hour12: false });
    onEvent({
      event: "phase",
      data: { phase: "downloading", detail: `Hot-swap → ${req.modelId}` },
    });
    onEvent({
      event: "log",
      data: {
        timestamp: now(),
        source: "server",
        level: "info",
        message: `Preview: trocando modelo na mesma VM para ${req.modelId} (${req.engine})`,
      },
    });
    await new Promise((r) => setTimeout(r, 600));
    onEvent({
      event: "ready",
      data: {
        endpointUrl: `http://100.84.12.5:${req.port}/v1`,
        tailscaleIp: "100.84.12.5",
        port: req.port,
        modelId: req.modelId,
        engine: req.engine,
        gpuName: "NVIDIA A100-SXM4-40GB",
        vramUsedGb: 34.2,
        vramTotalGb: 40.0,
      },
    });
    return;
  }
  const channel = new Channel<BridgeEvent>();
  channel.onmessage = onEvent;
  await invoke("hot_swap_model", { req, onEvent: channel });
}

export async function stopVmSession(
  sessionName: string | null,
  stopAll: boolean,
  onEvent: (event: BridgeEvent) => void,
): Promise<void> {
  if (!isTauriRuntime()) {
    onEvent({ event: "stopped", data: { sessionName, all: stopAll } });
    onEvent({
      event: "phase",
      data: { phase: "offline", detail: "Sessão encerrada (preview)" },
    });
    return;
  }
  const channel = new Channel<BridgeEvent>();
  channel.onmessage = onEvent;
  await invoke("stop_vm_session", {
    sessionName,
    stopAll,
    onEvent: channel,
  });
}

export async function testApiEndpoint(
  req: TestApiRequest,
): Promise<TestApiResult> {
  if (!isTauriRuntime()) {
    await new Promise((r) => setTimeout(r, 450));
    return {
      ok: true,
      statusCode: 200,
      model: req.modelHint || "preview-model",
      responseText: "Olá! Endpoint OpenAI privado via Tailscale respondendo normalmente (preview).",
      latencyMs: 680,
      completionTokens: 29,
      tokensPerSec: 42.6,
      error: null,
    };
  }
  return invoke<TestApiResult>("test_api_endpoint", { req });
}
