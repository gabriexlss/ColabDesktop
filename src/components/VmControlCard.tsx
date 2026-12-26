import { useState } from "react";
import {
  ChevronDown,
  Globe,
  Link2,
  Play,
  PlugZap,
  Power,
  RefreshCw,
  Timer,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@/components/ui/collapsible";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  GPU_OPTIONS,
  type ColabSessionItem,
  type GpuType,
  type SessionPhase,
} from "@/types/bridge";
import { cn } from "@/lib/utils";

export interface ExistingSessionTarget {
  endpoint?: string;
  name?: string;
  gpu?: string | null;
  shape?: string | null;
  variant?: string | null;
}

interface VmControlCardProps {
  selectedGpu: GpuType;
  onSelectGpu: (gpu: GpuType) => void;
  sessionName: string;
  onSessionNameChange: (name: string) => void;
  sessions: ColabSessionItem[];
  sessionsLoading: boolean;
  adoptingEndpoint: string | null;
  uptimeSeconds: number;
  gpuDetected: string | null;
  vramUsedGb: number | null;
  vramTotalGb: number | null;
  phase: SessionPhase;
  isBusy: boolean;
  onRefreshSessions: () => void;
  onAdoptSession: (
    endpoint: string,
    gpu?: string | null,
    shape?: string | null,
    variant?: string | null,
  ) => void;
  onStartVm: (
    reuseExisting: boolean,
    existingSession?: ExistingSessionTarget,
  ) => void;
  onOpenStopDialog: () => void;
}

function formatUptime(totalSeconds: number): string {
  const h = Math.floor(totalSeconds / 3600);
  const m = Math.floor((totalSeconds % 3600) / 60);
  const s = totalSeconds % 60;
  return [h, m, s].map((v) => String(v).padStart(2, "0")).join(":");
}

export function VmControlCard({
  selectedGpu,
  onSelectGpu,
  sessionName,
  onSessionNameChange,
  sessions,
  sessionsLoading,
  adoptingEndpoint,
  uptimeSeconds,
  gpuDetected,
  vramUsedGb,
  vramTotalGb,
  phase,
  isBusy,
  onRefreshSessions,
  onAdoptSession,
  onStartVm,
  onOpenStopDialog,
}: VmControlCardProps) {
  const [manualOpen, setManualOpen] = useState(false);
  const [manualEndpoint, setManualEndpoint] = useState("");
  const selectedGpuMeta = GPU_OPTIONS.find((g) => g.id === selectedGpu);

  const handleManualConnect = () => {
    const ep = manualEndpoint.trim();
    if (!ep) return;
    onStartVm(true, { endpoint: ep });
  };

  return (
    <Card>
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3 space-y-0 pb-4">
        <div>
          <CardTitle>Máquina Virtual (Google Colab)</CardTitle>
          <CardDescription>
            {gpuDetected
              ? `Ativa: ${gpuDetected}`
              : "Crie uma nova GPU ou conecte-se a uma sessão já aberta no site"}
          </CardDescription>
        </div>

        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1.5 rounded-md border border-[#2E373E] bg-[#080B0E] px-2.5 py-1.5">
            <Timer
              className={cn(
                "h-3.5 w-3.5",
                phase === "online" ? "text-[#22C55E]" : "text-[#64748B]",
              )}
              aria-hidden="true"
            />
            <span className="font-mono text-xs font-medium tabular-nums text-[#E4E9EE]">
              {formatUptime(uptimeSeconds)}
            </span>
          </div>

          <div className="flex items-center gap-1.5 rounded-md border border-[#2E373E] bg-[#080B0E] px-2.5 py-1.5">
            <span className="text-[11px] font-semibold text-[#B8C4CD]">
              VRAM
            </span>
            <span className="font-mono text-xs font-medium tabular-nums text-[#8ED5FF]">
              {vramUsedGb != null && vramTotalGb != null
                ? `${vramUsedGb.toFixed(1)} / ${vramTotalGb.toFixed(1)} GB`
                : `— / ${selectedGpuMeta?.vram ?? "40 GB"}`}
            </span>
          </div>
        </div>
      </CardHeader>

      <CardContent className="flex flex-col gap-4">
        {/* Session name */}
        <div className="space-y-1.5">
          <Label htmlFor="session-name-input">
            Nome da sessão local (usado ao criar ou vincular VM do site)
          </Label>
          <Input
            id="session-name-input"
            value={sessionName}
            onChange={(e) => onSessionNameChange(e.target.value)}
            placeholder="colab-llm"
            className="font-mono text-xs"
          />
        </div>

        {/* Existing Colab sessions (Web / CLI) */}
        <div className="rounded-lg border border-[#2E373E] bg-[#14191E]/75 p-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <PlugZap
                className="h-4 w-4 text-[#8ED5FF]"
                aria-hidden="true"
              />
              <span className="text-xs font-semibold text-[#E4E9EE]">
                Sessões existentes no Colab (Site / CLI)
              </span>
              <Badge
                variant={sessions.length > 0 ? "default" : "offline"}
                className="px-2 py-0 text-[10px] font-mono tabular-nums"
              >
                {sessions.length}
              </Badge>
            </div>

            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-7 px-2.5 text-[11px]"
              disabled={sessionsLoading}
              onClick={onRefreshSessions}
            >
              <RefreshCw
                className={cn("h-3 w-3", sessionsLoading && "animate-spin")}
                aria-hidden="true"
              />
              Atualizar sessões
            </Button>
          </div>

          {sessions.length === 0 ? (
            <p className="mt-2.5 text-xs leading-relaxed text-[#87929A]">
              Nenhuma sessão ativa encontrada. Você pode abrir uma GPU em{" "}
              <code className="rounded bg-[#080B0E] px-1 py-0.5 font-mono text-[11px] text-[#B8C4CD]">
                colab.research.google.com
              </code>{" "}
              e clicar em <strong className="text-[#E4E9EE]">Atualizar sessões</strong>,
              ou criar uma nova VM abaixo.
            </p>
          ) : (
            <div className="mt-3 flex flex-col gap-2">
              {sessions.map((s) => {
                const isAdopting = adoptingEndpoint === s.endpoint;
                return (
                  <div
                    key={`${s.name}-${s.endpoint}`}
                    className="flex flex-wrap items-center justify-between gap-2.5 rounded-md border border-[#2E373E] bg-[#080B0E] px-3 py-2.5"
                  >
                    <div className="min-w-0 flex-1 space-y-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        {s.isExternal ? (
                          <Badge
                            variant="loading"
                            className="px-2 py-0 text-[10px]"
                          >
                            <Globe className="h-2.5 w-2.5" aria-hidden="true" />
                            Web / Site
                          </Badge>
                        ) : (
                          <Badge
                            variant="online"
                            className="px-2 py-0 text-[10px]"
                          >
                            CLI: {s.name}
                          </Badge>
                        )}
                        {s.gpu && (
                          <Badge
                            variant="outline"
                            className="px-2 py-0 font-mono text-[10px]"
                          >
                            {s.gpu}
                          </Badge>
                        )}
                        {s.shape && (
                          <span className="font-mono text-[10px] text-[#87929A]">
                            {s.shape}
                          </span>
                        )}
                      </div>
                      <p
                        className="truncate font-mono text-[11px] text-[#B8C4CD]"
                        title={s.rawLine}
                      >
                        {s.endpoint}
                      </p>
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5">
                      {s.isExternal && (
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          className="h-7 px-2.5 text-[11px]"
                          disabled={isBusy || isAdopting}
                          onClick={() =>
                            onAdoptSession(s.endpoint, s.gpu, s.shape, s.variant)
                          }
                        >
                          <Link2 className="h-3 w-3" aria-hidden="true" />
                          {isAdopting ? "Vinculando..." : "Vincular"}
                        </Button>
                      )}
                      <Button
                        type="button"
                        variant="accent"
                        size="sm"
                        className="h-7 px-2.5 text-[11px]"
                        disabled={isBusy || isAdopting}
                        onClick={() =>
                          onStartVm(true, {
                            endpoint: s.isExternal ? s.endpoint : undefined,
                            name: s.isExternal ? undefined : s.name,
                            gpu: s.gpu,
                            shape: s.shape,
                            variant: s.variant,
                          })
                        }
                      >
                        <Play className="h-3 w-3" aria-hidden="true" />
                        Conectar e Subir API
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {/* Optional manual endpoint connect */}
          <Collapsible
            open={manualOpen}
            onOpenChange={setManualOpen}
            className="mt-2.5 border-t border-[#2E373E]/70 pt-2"
          >
            <CollapsibleTrigger asChild>
              <button
                type="button"
                className="flex items-center gap-1.5 text-[11px] font-medium text-[#87929A] transition-colors hover:text-[#8ED5FF] cursor-pointer"
              >
                <ChevronDown
                  className={cn(
                    "h-3.5 w-3.5 transition-transform",
                    manualOpen && "rotate-180",
                  )}
                  aria-hidden="true"
                />
                Conectar por Endpoint ID manual
              </button>
            </CollapsibleTrigger>
            <CollapsibleContent className="mt-2 flex flex-wrap items-center gap-2">
              <Input
                value={manualEndpoint}
                onChange={(e) => setManualEndpoint(e.target.value)}
                placeholder="Ex.: m-s-abc123... (de colab sessions)"
                className="h-8 flex-1 min-w-[200px] font-mono text-xs"
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-8 text-xs"
                disabled={isBusy || !manualEndpoint.trim() || adoptingEndpoint !== null}
                onClick={() => onAdoptSession(manualEndpoint.trim())}
              >
                <Link2 className="h-3 w-3" aria-hidden="true" />
                Vincular
              </Button>
              <Button
                type="button"
                variant="accent"
                size="sm"
                className="h-8 text-xs"
                disabled={isBusy || !manualEndpoint.trim()}
                onClick={handleManualConnect}
              >
                Conectar
              </Button>
            </CollapsibleContent>
          </Collapsible>
        </div>

        {/* GPU selector cards */}
        <div className="space-y-2">
          <span className="text-xs font-semibold text-[#B8C4CD]">
            Acelerador GPU (para criar nova VM)
          </span>
          <div
            role="radiogroup"
            aria-label="Selecionar GPU"
            className="grid grid-cols-2 gap-2 sm:grid-cols-5"
          >
            {GPU_OPTIONS.map((gpu) => {
              const selected = selectedGpu === gpu.id;
              return (
                <button
                  key={gpu.id}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  onClick={() => onSelectGpu(gpu.id)}
                  className={cn(
                    "flex flex-col gap-1 rounded-lg border p-3 text-left transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#8ED5FF] cursor-pointer",
                    selected
                      ? "border-[#8ED5FF] bg-[#8ED5FF]/15"
                      : "border-[#2E373E] bg-[#14191E] hover:border-[#8ED5FF]/55",
                  )}
                >
                  <span
                    className={cn(
                      "text-xs font-bold",
                      selected ? "text-[#8ED5FF]" : "text-[#E4E9EE]",
                    )}
                  >
                    {gpu.label}
                  </span>
                  <span className="font-mono text-xs text-[#B8C4CD]">
                    {gpu.vram}
                  </span>
                  <span className="text-[10px] text-[#87929A]">{gpu.hint}</span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Actions */}
        <div className="flex flex-wrap items-center gap-3 border-t border-[#2E373E] pt-4">
          <Button
            className="flex-1 min-w-[220px]"
            size="lg"
            disabled={isBusy}
            onClick={() => onStartVm(false)}
          >
            <Play className="h-4 w-4" aria-hidden="true" />
            {isBusy ? "Processando..." : "Iniciar GPU e Subir API"}
          </Button>

          <Button
            variant="destructive"
            size="lg"
            onClick={onOpenStopDialog}
          >
            <Power className="h-4 w-4" aria-hidden="true" />
            Parar VM
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
