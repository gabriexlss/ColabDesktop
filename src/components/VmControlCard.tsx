import { Play, Power, Timer } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  GPU_OPTIONS,
  type ColabSessionItem,
  type GpuType,
  type SessionPhase,
} from "@/types/bridge";
import { cn } from "@/lib/utils";

interface VmControlCardProps {
  selectedGpu: GpuType;
  onSelectGpu: (gpu: GpuType) => void;
  sessionName: string;
  onSessionNameChange: (name: string) => void;
  sessions: ColabSessionItem[];
  uptimeSeconds: number;
  gpuDetected: string | null;
  vramUsedGb: number | null;
  vramTotalGb: number | null;
  phase: SessionPhase;
  isBusy: boolean;
  onStartVm: (reuseExisting: boolean) => void;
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
  uptimeSeconds,
  gpuDetected,
  vramUsedGb,
  vramTotalGb,
  phase,
  isBusy,
  onStartVm,
  onOpenStopDialog,
}: VmControlCardProps) {
  const selectedGpuMeta = GPU_OPTIONS.find((g) => g.id === selectedGpu);
  const sessionAlreadyExists = sessions.some(
    (s) => s.name === sessionName.trim(),
  );

  return (
    <Card>
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3 space-y-0 pb-4">
        <div>
          <CardTitle>Máquina Virtual (Google Colab)</CardTitle>
          <CardDescription>
            {gpuDetected
              ? `Ativa: ${gpuDetected}`
              : "Selecione a GPU dedicada e controle o tempo de execução"}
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
        {/* Session name + active sessions quick pills */}
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-end justify-between gap-3">
            <div className="flex-1 min-w-[200px] space-y-1.5">
              <Label htmlFor="session-name-input">Nome da sessão</Label>
              <Input
                id="session-name-input"
                value={sessionName}
                onChange={(e) => onSessionNameChange(e.target.value)}
                placeholder="colab-llm"
                className="font-mono text-xs"
              />
            </div>

            {sessions.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="text-[11px] font-medium text-[#87929A]">
                  Ativas:
                </span>
                {sessions.map((s) => (
                  <button
                    key={s.name}
                    type="button"
                    onClick={() => onSessionNameChange(s.name)}
                    className={cn(
                      "rounded-full border px-2.5 py-1 font-mono text-[11px] transition-colors cursor-pointer",
                      sessionName.trim() === s.name
                        ? "border-[#22C55E]/50 bg-[#22C55E]/15 text-[#4ADE80]"
                        : "border-[#2E373E] bg-[#14191E] text-[#B8C4CD] hover:border-[#8ED5FF]/50",
                    )}
                  >
                    {s.name}
                    {s.gpu ? ` (${s.gpu})` : ""}
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* GPU selector cards */}
        <div className="space-y-2">
          <span className="text-xs font-semibold text-[#B8C4CD]">
            Acelerador GPU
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

          {sessionAlreadyExists && !isBusy && (
            <Button
              variant="accent"
              size="lg"
              onClick={() => onStartVm(true)}
            >
              Usar VM Ativa
            </Button>
          )}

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
