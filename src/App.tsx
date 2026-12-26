import { useState } from "react";
import { AlertCircle } from "lucide-react";
import { EndpointCard } from "@/components/EndpointCard";
import { HeaderBar } from "@/components/HeaderBar";
import { LiveLogsPanel } from "@/components/LiveLogsPanel";
import { ModelConfigCard } from "@/components/ModelConfigCard";
import { PresetModal } from "@/components/PresetModal";
import { SettingsModal } from "@/components/SettingsModal";
import { StopVmDialog } from "@/components/StopVmDialog";
import { TooltipProvider } from "@/components/ui/tooltip";
import { VmControlCard } from "@/components/VmControlCard";
import { useColabBridge } from "@/hooks/useColabBridge";
import type { ModelPreset } from "@/types/bridge";

export default function App() {
  const bridge = useColabBridge();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [stopDialogOpen, setStopDialogOpen] = useState(false);
  const [presetModalOpen, setPresetModalOpen] = useState(false);
  const [editingPreset, setEditingPreset] = useState<ModelPreset | null>(null);

  const openNewPreset = () => {
    setEditingPreset(null);
    setPresetModalOpen(true);
  };

  const openEditPreset = (preset: ModelPreset) => {
    setEditingPreset(preset);
    setPresetModalOpen(true);
  };

  const missingCli =
    bridge.environment !== null && !bridge.environment.colabFound;

  return (
    <TooltipProvider>
      <div className="relative min-h-screen bg-[#0B0E12] text-[#E4E9EE]">
        {/* Subtle ambient radial lights matching the Stitch glassmorphism aesthetic */}
        <div
          className="pointer-events-none fixed inset-0 overflow-hidden"
          aria-hidden="true"
        >
          <div className="absolute -top-24 left-1/4 h-96 w-96 rounded-full bg-[#8ED5FF]/6 blur-3xl" />
          <div className="absolute bottom-0 right-1/4 h-96 w-96 rounded-full bg-[#22C55E]/5 blur-3xl" />
        </div>

        <div className="relative z-10 mx-auto flex w-full max-w-7xl flex-col gap-5 px-5 py-5">
          <HeaderBar
            environment={bridge.environment}
            usage={bridge.usage}
            usageLoading={bridge.usageLoading}
            phase={bridge.phase}
            phaseDetail={bridge.phaseDetail}
            tailscaleIp={bridge.tailscaleIp}
            hasActiveVm={bridge.hasActiveVm}
            onRefreshUsage={bridge.refreshUsageAndSessions}
            onOpenSettings={() => setSettingsOpen(true)}
            onOpenStopDialog={() => setStopDialogOpen(true)}
          />

          {missingCli && (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-[#F59E0B]/40 bg-[#F59E0B]/10 px-4 py-2.5 text-xs text-[#FDE68A]">
              <div className="flex items-center gap-2">
                <AlertCircle className="h-4 w-4 shrink-0" aria-hidden="true" />
                <span>
                  O comando <code className="font-mono font-semibold">colab</code>{" "}
                  não foi encontrado neste ambiente. Instale com{" "}
                  <code className="font-mono">uv tool install google-colab-cli</code>{" "}
                  {bridge.environment?.isWindows ? "(dentro do WSL 2) " : ""}
                  ou configure o caminho nas Configurações.
                </span>
              </div>
              <button
                type="button"
                onClick={() => setSettingsOpen(true)}
                className="font-semibold underline hover:text-white cursor-pointer"
              >
                Abrir Configurações
              </button>
            </div>
          )}

          <main className="grid grid-cols-12 items-start gap-5">
            {/* Left column (7/12): VM Control + Model & Engine */}
            <div className="col-span-12 flex flex-col gap-5 lg:col-span-7">
              <VmControlCard
                selectedGpu={bridge.selectedGpu}
                onSelectGpu={bridge.setSelectedGpu}
                sessionName={bridge.sessionName}
                onSessionNameChange={bridge.setSessionName}
                sessions={bridge.sessions}
                sessionsLoading={bridge.usageLoading}
                adoptingEndpoint={bridge.adoptingEndpoint}
                uptimeSeconds={bridge.uptimeSeconds}
                gpuDetected={bridge.gpuDetected}
                vramUsedGb={bridge.vramUsedGb}
                vramTotalGb={bridge.vramTotalGb}
                phase={bridge.phase}
                isBusy={bridge.isBusy}
                onRefreshSessions={bridge.refreshUsageAndSessions}
                onAdoptSession={bridge.adoptSession}
                onStartVm={bridge.startSession}
                onOpenStopDialog={() => setStopDialogOpen(true)}
              />

              <ModelConfigCard
                presets={bridge.presets}
                activePresetId={bridge.activePresetId}
                engine={bridge.selectedEngine}
                modelId={bridge.modelId}
                ctxSize={bridge.ctxSize}
                kvCacheType={bridge.kvCacheType}
                loraUrl={bridge.loraUrl}
                port={bridge.port}
                hasActiveVm={bridge.hasActiveVm}
                isBusy={bridge.isBusy}
                onEngineChange={bridge.setSelectedEngine}
                onModelIdChange={bridge.setModelId}
                onCtxSizeChange={bridge.setCtxSize}
                onKvCacheTypeChange={bridge.setKvCacheType}
                onLoraUrlChange={bridge.setLoraUrl}
                onPortChange={bridge.setPort}
                onApplyPreset={bridge.applyPreset}
                onNewPreset={openNewPreset}
                onEditPreset={openEditPreset}
                onHotSwap={bridge.swapModelOnSameVm}
              />
            </div>

            {/* Right column (5/12): Ready Endpoint + Live Logs */}
            <div className="col-span-12 flex flex-col gap-5 lg:col-span-5">
              <EndpointCard
                endpointUrl={bridge.endpointUrl}
                testingApi={bridge.testingApi}
                apiTestResult={bridge.apiTestResult}
                onTestApi={bridge.runApiTest}
              />

              <LiveLogsPanel logs={bridge.logs} onClear={bridge.clearLogs} />
            </div>
          </main>
        </div>

        <SettingsModal
          open={settingsOpen}
          onOpenChange={setSettingsOpen}
          environment={bridge.environment}
          settings={bridge.settings}
          onSave={bridge.updateSettings}
        />

        <PresetModal
          open={presetModalOpen}
          onOpenChange={setPresetModalOpen}
          editingPreset={editingPreset}
          onSave={bridge.upsertPreset}
          onDelete={bridge.deletePreset}
        />

        <StopVmDialog
          open={stopDialogOpen}
          onOpenChange={setStopDialogOpen}
          sessionName={bridge.sessionName}
          onStopOne={() => bridge.stopSession(false)}
          onStopAll={() => bridge.stopSession(true)}
        />
      </div>
    </TooltipProvider>
  );
}
