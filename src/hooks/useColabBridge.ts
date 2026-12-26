import { useCallback, useEffect, useRef, useState } from "react";
import { DEFAULT_PRESETS } from "@/lib/default-presets";
import {
  adoptColabSession,
  fetchColabSessions,
  fetchColabUsage,
  getEnvironmentInfo,
  getPresets,
  getSettings,
  hotSwapModel,
  isTauriRuntime,
  savePresets,
  saveSettings,
  startVmAndServe,
  stopVmSession,
  testApiEndpoint,
} from "@/lib/tauri";
import type {
  BridgeEvent,
  ColabSessionItem,
  ColabUsageInfo,
  EngineType,
  EnvironmentInfo,
  GpuType,
  KvCacheType,
  LogEntry,
  ModelPreset,
  SaveSettingsRequest,
  SessionPhase,
  SettingsView,
  TestApiResult,
} from "@/types/bridge";

function nowTime(): string {
  return new Date().toLocaleTimeString("pt-BR", { hour12: false });
}

function makeLogId(): string {
  return `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export function useColabBridge() {
  const [environment, setEnvironment] = useState<EnvironmentInfo | null>(null);
  const [settings, setSettings] = useState<SettingsView | null>(null);
  const [presets, setPresets] = useState<ModelPreset[]>(DEFAULT_PRESETS);
  const [activePresetId, setActivePresetId] = useState<string | null>(
    DEFAULT_PRESETS[0].id,
  );

  const [usage, setUsage] = useState<ColabUsageInfo | null>(null);
  const [usageLoading, setUsageLoading] = useState(false);
  const [usageError, setUsageError] = useState<string | null>(null);

  const [sessions, setSessions] = useState<ColabSessionItem[]>([]);
  const [sessionName, setSessionName] = useState("colab-llm");
  const [selectedGpu, setSelectedGpu] = useState<GpuType>("a100_40");
  const [selectedEngine, setSelectedEngine] =
    useState<EngineType>("llama-server");
  const [modelId, setModelId] = useState(DEFAULT_PRESETS[0].modelId);
  const [ctxSize, setCtxSize] = useState(32768);
  const [kvCacheType, setKvCacheType] = useState<KvCacheType>("q8_0");
  const [loraUrl, setLoraUrl] = useState("");
  const [port, setPort] = useState(8080);

  const [phase, setPhase] = useState<SessionPhase>("offline");
  const [phaseDetail, setPhaseDetail] = useState("Pronto para iniciar");
  const [gpuDetected, setGpuDetected] = useState<string | null>(null);
  const [vramUsedGb, setVramUsedGb] = useState<number | null>(null);
  const [vramTotalGb, setVramTotalGb] = useState<number | null>(null);
  const [tailscaleIp, setTailscaleIp] = useState<string | null>(null);
  const [endpointUrl, setEndpointUrl] = useState<string | null>(null);
  const [onlineSince, setOnlineSince] = useState<number | null>(null);
  const [uptimeSeconds, setUptimeSeconds] = useState(0);

  const [testingApi, setTestingApi] = useState(false);
  const [apiTestResult, setApiTestResult] = useState<TestApiResult | null>(
    null,
  );

  const [logs, setLogs] = useState<LogEntry[]>([
    {
      id: makeLogId(),
      timestamp: nowTime(),
      source: "colab",
      level: "info",
      message: isTauriRuntime()
        ? "ColabDesktop pronto. Configure sua TAILSCALE_AUTHKEY e clique em Iniciar GPU e Subir API."
        : "Modo preview web ativo (fora do Tauri Desktop). Todas as ações são simuladas localmente.",
    },
  ]);

  const [adoptingEndpoint, setAdoptingEndpoint] = useState<string | null>(null);
  const busyRef = useRef(false);
  const sawErrorEventRef = useRef(false);

  const appendLog = useCallback(
    (source: string, level: string, message: string, timestamp?: string) => {
      setLogs((prev) => {
        const next = [
          ...prev,
          {
            id: makeLogId(),
            timestamp: timestamp ?? nowTime(),
            source,
            level,
            message,
          },
        ];
        return next.length > 1500 ? next.slice(next.length - 1500) : next;
      });
    },
    [],
  );

  const handleBridgeEvent = useCallback(
    (evt: BridgeEvent) => {
      switch (evt.event) {
        case "log":
          appendLog(
            evt.data.source,
            evt.data.level,
            evt.data.message,
            evt.data.timestamp,
          );
          break;
        case "phase":
          setPhase(evt.data.phase);
          setPhaseDetail(evt.data.detail);
          break;
        case "hardware":
          setGpuDetected(evt.data.gpuName);
          if (evt.data.vramUsedGb !== null) setVramUsedGb(evt.data.vramUsedGb);
          if (evt.data.vramTotalGb !== null)
            setVramTotalGb(evt.data.vramTotalGb);
          break;
        case "ready":
          setPhase("online");
          setPhaseDetail("API OpenAI pronta via Tailscale");
          setEndpointUrl(evt.data.endpointUrl);
          setTailscaleIp(evt.data.tailscaleIp);
          if (evt.data.gpuName) setGpuDetected(evt.data.gpuName);
          if (evt.data.vramUsedGb !== null) setVramUsedGb(evt.data.vramUsedGb);
          if (evt.data.vramTotalGb !== null)
            setVramTotalGb(evt.data.vramTotalGb);
          setOnlineSince((prev) => prev ?? Date.now());
          setApiTestResult(null);
          break;
        case "stopped":
          setEndpointUrl(null);
          setTailscaleIp(null);
          setGpuDetected(null);
          setVramUsedGb(null);
          setVramTotalGb(null);
          setOnlineSince(null);
          setUptimeSeconds(0);
          setApiTestResult(null);
          setPhase("offline");
          setPhaseDetail("Sessão encerrada");
          break;
        case "error":
          sawErrorEventRef.current = true;
          setPhase("error");
          setPhaseDetail(evt.data.message);
          appendLog("colab", "error", evt.data.message);
          break;
      }
    },
    [appendLog],
  );

  const refreshUsageAndSessions = useCallback(async () => {
    setUsageLoading(true);
    setUsageError(null);
    try {
      const [u, s] = await Promise.all([
        fetchColabUsage(),
        fetchColabSessions(),
      ]);
      setUsage(u);
      setSessions(s.sessions);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setUsageError(msg);
      appendLog("colab", "stderr", `Diagnóstico Colab: ${msg}`);
    } finally {
      setUsageLoading(false);
    }
  }, [appendLog]);

  useEffect(() => {
    let active = true;
    (async () => {
      try {
        const [env, cfg, loadedPresets] = await Promise.all([
          getEnvironmentInfo(),
          getSettings(),
          getPresets(),
        ]);
        if (!active) return;
        setEnvironment(env);
        setSettings(cfg);
        if (cfg.defaultSessionName) {
          setSessionName(cfg.defaultSessionName);
        }
        if (loadedPresets.length > 0) {
          setPresets(loadedPresets);
          setActivePresetId(loadedPresets[0].id);
          setSelectedGpu(loadedPresets[0].gpu);
          setSelectedEngine(loadedPresets[0].engine);
          setModelId(loadedPresets[0].modelId);
          setCtxSize(loadedPresets[0].ctxSize);
          setKvCacheType(loadedPresets[0].kvCacheType);
          setLoraUrl(loadedPresets[0].loraUrl);
          setPort(loadedPresets[0].port);
        }
        if (env.colabFound) {
          void refreshUsageAndSessions();
        }
      } catch (err) {
        if (!active) return;
        appendLog(
          "colab",
          "error",
          `Erro ao inicializar: ${err instanceof Error ? err.message : String(err)}`,
        );
      }
    })();
    return () => {
      active = false;
    };
  }, [appendLog, refreshUsageAndSessions]);

  useEffect(() => {
    if (!onlineSince) return;
    const id = window.setInterval(() => {
      setUptimeSeconds(Math.floor((Date.now() - onlineSince) / 1000));
    }, 1000);
    return () => window.clearInterval(id);
  }, [onlineSince]);

  const applyPreset = useCallback((preset: ModelPreset) => {
    setActivePresetId(preset.id);
    setSelectedGpu(preset.gpu);
    setSelectedEngine(preset.engine);
    setModelId(preset.modelId);
    setCtxSize(preset.ctxSize);
    setKvCacheType(preset.kvCacheType);
    setLoraUrl(preset.loraUrl);
    setPort(preset.port);
  }, []);

  const upsertPreset = useCallback(
    async (preset: ModelPreset) => {
      const exists = presets.some((p) => p.id === preset.id);
      const next = exists
        ? presets.map((p) => (p.id === preset.id ? preset : p))
        : [...presets, preset];
      const saved = await savePresets(next);
      setPresets(saved);
      applyPreset(preset);
      appendLog("colab", "info", `Preset salvo: ${preset.name}`);
    },
    [presets, applyPreset, appendLog],
  );

  const deletePreset = useCallback(
    async (presetId: string) => {
      const next = presets.filter((p) => p.id !== presetId);
      const saved = await savePresets(next);
      setPresets(saved);
      if (activePresetId === presetId) {
        setActivePresetId(saved[0]?.id ?? null);
      }
      appendLog("colab", "info", "Preset removido.");
    },
    [presets, activePresetId, appendLog],
  );

  const updateSettings = useCallback(
    async (payload: SaveSettingsRequest) => {
      const saved = await saveSettings(payload);
      setSettings(saved);
      if (saved.defaultSessionName) {
        setSessionName(saved.defaultSessionName);
      }
      const env = await getEnvironmentInfo();
      setEnvironment(env);
      appendLog(
        "colab",
        "info",
        `Configurações salvas (cofre: ${saved.secretStorageBackend}).`,
      );
      if (env.colabFound) {
        void refreshUsageAndSessions();
      }
      return saved;
    },
    [appendLog, refreshUsageAndSessions],
  );

  const adoptSession = useCallback(
    async (
      endpoint: string,
      gpu?: string | null,
      shape?: string | null,
      variant?: string | null,
    ) => {
      const targetName = sessionName.trim() || "colab-llm";
      setAdoptingEndpoint(endpoint);
      try {
        const snap = await adoptColabSession({
          endpoint: endpoint.trim(),
          sessionName: targetName,
          gpu: gpu ?? null,
          shape: shape ?? null,
          variant: variant ?? null,
        });
        setSessions(snap.sessions);
        setSessionName(targetName);
        appendLog(
          "colab",
          "success",
          `Sessão '${endpoint.trim()}' vinculada como '${targetName}'.`,
        );
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        appendLog("colab", "error", msg);
      } finally {
        setAdoptingEndpoint(null);
      }
    },
    [sessionName, appendLog],
  );

  const startSession = useCallback(
    async (
      reuseExistingVm = false,
      existingSession?: {
        endpoint?: string;
        name?: string;
        gpu?: string | null;
        shape?: string | null;
        variant?: string | null;
      },
    ) => {
      if (busyRef.current) return;
      busyRef.current = true;
      sawErrorEventRef.current = false;
      setApiTestResult(null);

      const resolvedName =
        existingSession?.name && existingSession.name !== "?"
          ? existingSession.name
          : sessionName.trim() || "colab-llm";
      if (existingSession) {
        setSessionName(resolvedName);
      }

      try {
        await startVmAndServe(
          {
            sessionName: resolvedName,
            reuseExistingVm,
            existingEndpoint: existingSession?.endpoint ?? null,
            existingGpu: existingSession?.gpu ?? null,
            existingShape: existingSession?.shape ?? null,
            existingVariant: existingSession?.variant ?? null,
            gpu: selectedGpu,
            engine: selectedEngine,
            modelId,
            ctxSize,
            kvCacheType,
            loraUrl,
            port,
          },
          handleBridgeEvent,
        );
        void refreshUsageAndSessions();
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setPhase("error");
        setPhaseDetail(msg);
        if (!sawErrorEventRef.current) {
          appendLog("colab", "error", msg);
        }
      } finally {
        busyRef.current = false;
      }
    },
    [
      sessionName,
      selectedGpu,
      selectedEngine,
      modelId,
      ctxSize,
      kvCacheType,
      loraUrl,
      port,
      handleBridgeEvent,
      refreshUsageAndSessions,
      appendLog,
    ],
  );

  const swapModelOnSameVm = useCallback(async () => {
    if (busyRef.current) return;
    busyRef.current = true;
    sawErrorEventRef.current = false;
    setApiTestResult(null);
    try {
      await hotSwapModel(
        {
          sessionName: sessionName.trim() || "colab-llm",
          engine: selectedEngine,
          modelId,
          ctxSize,
          kvCacheType,
          loraUrl,
          port,
        },
        handleBridgeEvent,
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setPhase("error");
      setPhaseDetail(msg);
      if (!sawErrorEventRef.current) {
        appendLog("server", "error", msg);
      }
    } finally {
      busyRef.current = false;
    }
  }, [
    sessionName,
    selectedEngine,
    modelId,
    ctxSize,
    kvCacheType,
    loraUrl,
    port,
    handleBridgeEvent,
    appendLog,
  ]);

  const stopSession = useCallback(
    async (stopAll: boolean) => {
      try {
        await stopVmSession(
          stopAll ? null : sessionName.trim() || "colab-llm",
          stopAll,
          handleBridgeEvent,
        );
        void refreshUsageAndSessions();
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        appendLog("colab", "error", msg);
      } finally {
        busyRef.current = false;
      }
    },
    [sessionName, handleBridgeEvent, refreshUsageAndSessions, appendLog],
  );

  const runApiTest = useCallback(async () => {
    if (!endpointUrl) return;
    setTestingApi(true);
    try {
      const result = await testApiEndpoint({
        endpointUrl,
        modelHint: modelId,
        prompt: null,
      });
      setApiTestResult(result);
      if (result.ok) {
        appendLog(
          "health",
          "success",
          `POST /v1/chat/completions ${result.statusCode} OK (${result.tokensPerSec} tok/s • ${result.latencyMs}ms)`,
        );
      } else {
        appendLog(
          "health",
          "error",
          `Teste falhou: ${result.error ?? `HTTP ${result.statusCode}`}`,
        );
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setApiTestResult({
        ok: false,
        statusCode: 0,
        model: modelId,
        responseText: "",
        latencyMs: 0,
        completionTokens: 0,
        tokensPerSec: 0,
        error: msg,
      });
      appendLog("health", "error", `Teste falhou: ${msg}`);
    } finally {
      setTestingApi(false);
    }
  }, [endpointUrl, modelId, appendLog]);

  const clearLogs = useCallback(() => {
    setLogs([
      {
        id: makeLogId(),
        timestamp: nowTime(),
        source: "colab",
        level: "info",
        message: "Logs limpos.",
      },
    ]);
  }, []);

  const isBusy =
    phase === "allocating" ||
    phase === "provisioning" ||
    phase === "downloading" ||
    phase === "stopping";

  const hasActiveVm =
    phase === "online" ||
    isBusy ||
    sessions.some((s) => s.name === sessionName.trim());

  return {
    environment,
    settings,
    presets,
    activePresetId,
    usage,
    usageLoading,
    usageError,
    sessions,
    sessionName,
    setSessionName,
    selectedGpu,
    setSelectedGpu,
    selectedEngine,
    setSelectedEngine,
    modelId,
    setModelId,
    ctxSize,
    setCtxSize,
    kvCacheType,
    setKvCacheType,
    loraUrl,
    setLoraUrl,
    port,
    setPort,
    phase,
    phaseDetail,
    gpuDetected,
    vramUsedGb,
    vramTotalGb,
    tailscaleIp,
    endpointUrl,
    uptimeSeconds,
    testingApi,
    apiTestResult,
    logs,
    isBusy,
    hasActiveVm,
    adoptingEndpoint,
    applyPreset,
    upsertPreset,
    deletePreset,
    updateSettings,
    refreshUsageAndSessions,
    adoptSession,
    startSession,
    swapModelOnSameVm,
    stopSession,
    runApiTest,
    clearLogs,
  };
}
