export type GpuType = "t4" | "l4" | "a100_40" | "a100_80" | "g4";
export type EngineType = "llama-server" | "vllm";
export type KvCacheType = "f16" | "q8_0" | "q4_0";

export type SessionPhase =
  | "offline"
  | "allocating"
  | "provisioning"
  | "downloading"
  | "online"
  | "stopping"
  | "error";

export interface LogEntry {
  id: string;
  timestamp: string;
  source: string;
  level: string;
  message: string;
}

export type BridgeEvent =
  | {
      event: "log";
      data: {
        timestamp: string;
        source: string;
        level: string;
        message: string;
      };
    }
  | {
      event: "phase";
      data: {
        phase: SessionPhase;
        detail: string;
      };
    }
  | {
      event: "hardware";
      data: {
        gpuName: string;
        cudaVersion: string | null;
        vramUsedGb: number | null;
        vramTotalGb: number | null;
        diskSummary: string | null;
      };
    }
  | {
      event: "ready";
      data: {
        endpointUrl: string;
        tailscaleIp: string;
        port: number;
        modelId: string;
        engine: string;
        gpuName: string | null;
        vramUsedGb: number | null;
        vramTotalGb: number | null;
      };
    }
  | {
      event: "stopped";
      data: {
        sessionName: string | null;
        all: boolean;
      };
    }
  | {
      event: "error";
      data: {
        message: string;
      };
    };

export interface EnvironmentInfo {
  os: string;
  isWindows: boolean;
  label: string;
  colabFound: boolean;
  colabVersion: string | null;
  resolvedBinary: string | null;
  wslDistros: string[];
  activeWslDistro: string | null;
}

export interface ColabUsageInfo {
  balanceCcu: number | null;
  usageRatePerHr: number | null;
  activeAssignments: number | null;
  rawOutput: string;
}

export interface ColabSessionItem {
  name: string;
  endpoint: string;
  isExternal: boolean;
  gpu: string | null;
  shape: string | null;
  variant: string | null;
  status: string | null;
  rawLine: string;
}

export interface AdoptSessionRequest {
  endpoint: string;
  sessionName: string;
  gpu?: string | null;
  shape?: string | null;
  variant?: string | null;
}

export interface SessionsSnapshot {
  sessions: ColabSessionItem[];
  rawSessionsOutput: string;
  rawStatusOutput: string;
}

export interface SettingsView {
  colabBinaryPath: string;
  wslDistro: string;
  defaultSessionName: string;
  hasTailscaleKey: boolean;
  tailscaleKeyPreview: string | null;
  hasHfToken: boolean;
  hfTokenPreview: string | null;
  secretStorageBackend: string;
}

export interface SaveSettingsRequest {
  colabBinaryPath: string;
  wslDistro: string;
  defaultSessionName: string;
  tailscaleAuthkey: string | null;
  clearTailscaleKey: boolean;
  hfToken: string | null;
  clearHfToken: boolean;
}

export interface ModelPreset {
  id: string;
  name: string;
  gpu: GpuType;
  engine: EngineType;
  modelId: string;
  ctxSize: number;
  kvCacheType: KvCacheType;
  loraUrl: string;
  port: number;
  note: string;
}

export interface StartSessionRequest {
  sessionName: string;
  reuseExistingVm: boolean;
  existingEndpoint?: string | null;
  existingGpu?: string | null;
  existingShape?: string | null;
  existingVariant?: string | null;
  gpu: GpuType;
  engine: EngineType;
  modelId: string;
  ctxSize: number;
  kvCacheType: KvCacheType;
  loraUrl: string;
  port: number;
}

export interface HotSwapRequest {
  sessionName: string;
  engine: EngineType;
  modelId: string;
  ctxSize: number;
  kvCacheType: KvCacheType;
  loraUrl: string;
  port: number;
}

export interface TestApiRequest {
  endpointUrl: string;
  modelHint: string | null;
  prompt: string | null;
}

export interface TestApiResult {
  ok: boolean;
  statusCode: number;
  model: string;
  responseText: string;
  latencyMs: number;
  completionTokens: number;
  tokensPerSec: number;
  error: string | null;
}

export interface GpuOption {
  id: GpuType;
  label: string;
  vram: string;
  vramGb: number;
  hint: string;
  highMem: boolean;
}

export const GPU_OPTIONS: GpuOption[] = [
  {
    id: "t4",
    label: "T4",
    vram: "16 GB",
    vramGb: 16,
    hint: "Testes rápidos",
    highMem: false,
  },
  {
    id: "l4",
    label: "L4",
    vram: "24 GB",
    vramGb: 24,
    hint: "Custo-benefício",
    highMem: false,
  },
  {
    id: "a100_40",
    label: "A100 40GB",
    vram: "40 GB",
    vramGb: 40,
    hint: "Padrão 40 GB",
    highMem: false,
  },
  {
    id: "a100_80",
    label: "A100 80GB",
    vram: "80 GB",
    vramGb: 80,
    hint: "--high-mem",
    highMem: true,
  },
  {
    id: "g4",
    label: "G4 96GB",
    vram: "96 GB",
    vramGb: 96,
    hint: "Blackwell single-shape",
    highMem: false,
  },
];
