import {
  Cpu,
  Power,
  RefreshCw,
  Settings,
  ShieldCheck,
  Terminal,
  Zap,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type {
  ColabUsageInfo,
  EnvironmentInfo,
  SessionPhase,
} from "@/types/bridge";
import { cn } from "@/lib/utils";

interface HeaderBarProps {
  environment: EnvironmentInfo | null;
  usage: ColabUsageInfo | null;
  usageLoading: boolean;
  phase: SessionPhase;
  phaseDetail: string;
  tailscaleIp: string | null;
  hasActiveVm: boolean;
  onRefreshUsage: () => void;
  onOpenSettings: () => void;
  onOpenStopDialog: () => void;
}

const PHASE_META: Record<
  SessionPhase,
  {
    label: string;
    variant: "offline" | "loading" | "online" | "danger";
    dotClass: string;
  }
> = {
  offline: {
    label: "Offline",
    variant: "offline",
    dotClass: "bg-[#64748B]",
  },
  allocating: {
    label: "Alocando GPU",
    variant: "loading",
    dotClass: "bg-[#F59E0B] animate-pulse",
  },
  provisioning: {
    label: "Provisionando",
    variant: "loading",
    dotClass: "bg-[#F59E0B] animate-pulse",
  },
  downloading: {
    label: "Baixando Modelo",
    variant: "loading",
    dotClass: "bg-[#F59E0B] animate-pulse",
  },
  online: {
    label: "API Online",
    variant: "online",
    dotClass: "bg-[#22C55E]",
  },
  stopping: {
    label: "Encerrando",
    variant: "loading",
    dotClass: "bg-[#F59E0B] animate-pulse",
  },
  error: {
    label: "Erro",
    variant: "danger",
    dotClass: "bg-[#EF4444]",
  },
};

export function HeaderBar({
  environment,
  usage,
  usageLoading,
  phase,
  phaseDetail,
  tailscaleIp,
  hasActiveVm,
  onRefreshUsage,
  onOpenSettings,
  onOpenStopDialog,
}: HeaderBarProps) {
  const phaseInfo = PHASE_META[phase];

  return (
    <header className="glass-panel flex flex-wrap items-center justify-between gap-4 rounded-xl px-5 py-3">
      {/* Left: Brand + Session Status + Environment */}
      <div className="flex flex-wrap items-center gap-3">
        <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-[#8ED5FF]/35 bg-[#8ED5FF]/12 text-[#8ED5FF]">
          <Cpu className="h-5 w-5" aria-hidden="true" />
        </div>
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="flex items-baseline gap-2">
            <h1 className="font-headline text-xl font-bold tracking-tight text-[#E4E9EE]">
              ColabDesktop
            </h1>
            <span className="font-mono text-[11px] text-[#64748B]">
              v{__APP_VERSION__}
            </span>
          </div>
          <Badge variant={phaseInfo.variant} role="status" title={phaseDetail}>
            <span
              className={cn("h-2 w-2 rounded-full", phaseInfo.dotClass)}
              aria-hidden="true"
            />
            {phaseInfo.label}
          </Badge>
          {environment && (
            <Badge
              variant={environment.colabFound ? "outline" : "danger"}
              className="hidden sm:inline-flex"
              title={environment.resolvedBinary ?? "colab CLI não encontrado"}
            >
              <Terminal className="h-3 w-3" aria-hidden="true" />
              <span>{environment.label}</span>
              <span className="text-[#64748B]">•</span>
              <span
                className={
                  environment.colabFound ? "text-[#4ADE80]" : "text-[#F87171]"
                }
              >
                {environment.colabFound ? "colab OK" : "CLI ausente"}
              </span>
            </Badge>
          )}
        </div>
      </div>

      {/* Right: Credits + Tailscale + Stop + Settings */}
      <div className="flex flex-wrap items-center gap-2.5">
        <div className="flex items-center gap-2 rounded-lg border border-[#2E373E] bg-[#14191E] px-3 py-1.5">
          <Zap className="h-4 w-4 text-[#FFC176]" aria-hidden="true" />
          <div className="flex items-baseline gap-2">
            <span className="text-xs font-semibold tabular-nums text-[#E4E9EE]">
              {usage?.balanceCcu != null
                ? `${usage.balanceCcu.toFixed(1)} CCUs`
                : "— CCUs"}
            </span>
            {usage?.usageRatePerHr != null && (
              <span className="font-mono text-xs tabular-nums text-[#B8C4CD]">
                {usage.usageRatePerHr.toFixed(1)} cr/h
              </span>
            )}
          </div>
          <button
            type="button"
            onClick={onRefreshUsage}
            disabled={usageLoading}
            aria-label="Atualizar saldo de créditos do Colab"
            className="rounded p-1 text-[#B8C4CD] transition-colors hover:bg-[#252B32] hover:text-[#E4E9EE] disabled:opacity-50 cursor-pointer"
          >
            <RefreshCw
              className={cn("h-3.5 w-3.5", usageLoading && "animate-spin")}
              aria-hidden="true"
            />
          </button>
        </div>

        <div className="flex items-center gap-1.5 rounded-full border border-[#2E373E] bg-[#14191E] px-3 py-1.5">
          <ShieldCheck
            className={cn(
              "h-3.5 w-3.5",
              tailscaleIp ? "text-[#22C55E]" : "text-[#64748B]",
            )}
            aria-hidden="true"
          />
          <span className="font-mono text-xs text-[#E4E9EE]">
            {tailscaleIp ? tailscaleIp : "Tailscale offline"}
          </span>
        </div>

        {hasActiveVm && (
          <Button
            variant="destructive"
            size="sm"
            onClick={onOpenStopDialog}
            className="gap-1.5"
          >
            <Power className="h-3.5 w-3.5" aria-hidden="true" />
            Parar VM
          </Button>
        )}

        <Button
          variant="outline"
          size="icon"
          onClick={onOpenSettings}
          aria-label="Abrir Configurações"
        >
          <Settings className="h-4 w-4" aria-hidden="true" />
        </Button>
      </div>
    </header>
  );
}
