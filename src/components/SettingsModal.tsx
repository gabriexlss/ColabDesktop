import { useEffect, useState } from "react";
import { Eye, EyeOff, KeyRound, Shield, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import type {
  EnvironmentInfo,
  SaveSettingsRequest,
  SettingsView,
} from "@/types/bridge";

interface SettingsModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  environment: EnvironmentInfo | null;
  settings: SettingsView | null;
  onSave: (payload: SaveSettingsRequest) => Promise<SettingsView>;
}

export function SettingsModal({
  open,
  onOpenChange,
  environment,
  settings,
  onSave,
}: SettingsModalProps) {
  const [colabPath, setColabPath] = useState("");
  const [wslDistro, setWslDistro] = useState("");
  const [defaultSession, setDefaultSession] = useState("colab-llm");
  const [tsKey, setTsKey] = useState("");
  const [hfToken, setHfToken] = useState("");
  const [showTsKey, setShowTsKey] = useState(false);
  const [showHfToken, setShowHfToken] = useState(false);
  const [clearTsKey, setClearTsKey] = useState(false);
  const [clearHfToken, setClearHfToken] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open || !settings) return;
    setColabPath(settings.colabBinaryPath);
    setWslDistro(settings.wslDistro);
    setDefaultSession(settings.defaultSessionName || "colab-llm");
    setTsKey("");
    setHfToken("");
    setClearTsKey(false);
    setClearHfToken(false);
    setError(null);
  }, [open, settings]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave({
        colabBinaryPath: colabPath,
        wslDistro,
        defaultSessionName: defaultSession,
        tailscaleAuthkey: tsKey.trim() ? tsKey.trim() : null,
        clearTailscaleKey: clearTsKey,
        hfToken: hfToken.trim() ? hfToken.trim() : null,
        clearHfToken,
      });
      onOpenChange(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const wslDistros = environment?.wslDistros ?? [];
  const backendLabel =
    settings?.secretStorageBackend === "keyring"
      ? "Cofre nativo do SO (Keyring)"
      : "Arquivo local privado (0600)";

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <form onSubmit={handleSubmit}>
          <DialogHeader>
            <DialogTitle>Configurações</DialogTitle>
            <DialogDescription>
              Credenciais privadas e ambiente local ({environment?.label ?? "Detecção automática"})
            </DialogDescription>
          </DialogHeader>

          <div className="flex flex-col gap-4 px-6 py-5">
            {/* Tailscale Auth Key */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <Label htmlFor="ts-authkey-input" className="flex items-center gap-1.5">
                  <Shield className="h-3.5 w-3.5 text-[#22C55E]" aria-hidden="true" />
                  TAILSCALE_AUTHKEY
                </Label>
                {settings?.hasTailscaleKey && !clearTsKey && (
                  <button
                    type="button"
                    onClick={() => setClearTsKey(true)}
                    className="inline-flex items-center gap-1 text-[11px] text-[#F87171] hover:underline cursor-pointer"
                  >
                    <Trash2 className="h-3 w-3" aria-hidden="true" />
                    Limpar salva
                  </button>
                )}
              </div>
              <div className="relative">
                <Input
                  id="ts-authkey-input"
                  type={showTsKey ? "text" : "password"}
                  value={tsKey}
                  onChange={(e) => {
                    setTsKey(e.target.value);
                    setClearTsKey(false);
                  }}
                  placeholder={
                    clearTsKey
                      ? "Será removida ao salvar"
                      : settings?.tailscaleKeyPreview ?? "tskey-auth-..."
                  }
                  className="pr-10 font-mono text-xs"
                  autoComplete="off"
                />
                <button
                  type="button"
                  onClick={() => setShowTsKey((v) => !v)}
                  aria-label={showTsKey ? "Ocultar chave Tailscale" : "Mostrar chave Tailscale"}
                  className="absolute right-2.5 top-1/2 -translate-y-1/2 text-[#87929A] hover:text-[#E4E9EE] cursor-pointer"
                >
                  {showTsKey ? (
                    <EyeOff className="h-4 w-4" aria-hidden="true" />
                  ) : (
                    <Eye className="h-4 w-4" aria-hidden="true" />
                  )}
                </button>
              </div>
            </div>

            {/* HF Token */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <Label htmlFor="hf-token-input" className="flex items-center gap-1.5">
                  <KeyRound className="h-3.5 w-3.5 text-[#FFC176]" aria-hidden="true" />
                  HF_TOKEN (opcional)
                </Label>
                {settings?.hasHfToken && !clearHfToken && (
                  <button
                    type="button"
                    onClick={() => setClearHfToken(true)}
                    className="inline-flex items-center gap-1 text-[11px] text-[#F87171] hover:underline cursor-pointer"
                  >
                    <Trash2 className="h-3 w-3" aria-hidden="true" />
                    Limpar salvo
                  </button>
                )}
              </div>
              <div className="relative">
                <Input
                  id="hf-token-input"
                  type={showHfToken ? "text" : "password"}
                  value={hfToken}
                  onChange={(e) => {
                    setHfToken(e.target.value);
                    setClearHfToken(false);
                  }}
                  placeholder={
                    clearHfToken
                      ? "Será removido ao salvar"
                      : settings?.hfTokenPreview ?? "hf_..."
                  }
                  className="pr-10 font-mono text-xs"
                  autoComplete="off"
                />
                <button
                  type="button"
                  onClick={() => setShowHfToken((v) => !v)}
                  aria-label={showHfToken ? "Ocultar HF Token" : "Mostrar HF Token"}
                  className="absolute right-2.5 top-1/2 -translate-y-1/2 text-[#87929A] hover:text-[#E4E9EE] cursor-pointer"
                >
                  {showHfToken ? (
                    <EyeOff className="h-4 w-4" aria-hidden="true" />
                  ) : (
                    <Eye className="h-4 w-4" aria-hidden="true" />
                  )}
                </button>
              </div>
            </div>

            {/* Colab binary path */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <Label htmlFor="colab-path-input">
                  Caminho do binário colab (opcional)
                </Label>
                {colabPath.trim().length > 0 && (
                  <button
                    type="button"
                    onClick={() => setColabPath("")}
                    className="text-[11px] font-medium text-[#8ED5FF] hover:underline cursor-pointer"
                  >
                    Usar automático
                  </button>
                )}
              </div>
              <Input
                id="colab-path-input"
                value={colabPath}
                onChange={(e) => setColabPath(e.target.value)}
                placeholder="Deixe vazio para detectar automaticamente (ex.: ~/.local/bin/colab)"
                className="font-mono text-xs"
              />
              <p className="text-[11px] text-[#87929A]">
                Deixe em branco para detectar automaticamente no{" "}
                <code className="font-mono">PATH</code> ou em{" "}
                <code className="font-mono">~/.local/bin/colab</code>. Se informar
                caminho absoluto, comece com <code className="font-mono">/</code>{" "}
                (sem <code className="font-mono">~/</code>).
              </p>
              {environment?.resolvedBinary && (
                <p className="font-mono text-[11px] text-[#4ADE80]">
                  Detectado: {environment.resolvedBinary}
                </p>
              )}
            </div>

            {/* WSL Distro (Windows only) */}
            {environment?.isWindows && (
              <div className="space-y-1.5">
                <Label htmlFor="wsl-distro-input">Distro WSL 2</Label>
                {wslDistros.length > 0 ? (
                  <Select
                    value={wslDistro || "__default__"}
                    onValueChange={(v) =>
                      setWslDistro(v === "__default__" ? "" : v)
                    }
                  >
                    <SelectTrigger id="wsl-distro-input" className="font-mono text-xs">
                      <SelectValue placeholder="Distro padrão" />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="__default__">Distro padrão do WSL</SelectItem>
                      {wslDistros.map((d) => (
                        <SelectItem key={d} value={d}>
                          {d}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                ) : (
                  <Input
                    id="wsl-distro-input"
                    value={wslDistro}
                    onChange={(e) => setWslDistro(e.target.value)}
                    placeholder="Ubuntu-24.04 (vazio = padrão)"
                    className="font-mono text-xs"
                  />
                )}
              </div>
            )}

            {/* Default session */}
            <div className="space-y-1.5">
              <Label htmlFor="default-session-input">Sessão padrão</Label>
              <Input
                id="default-session-input"
                value={defaultSession}
                onChange={(e) => setDefaultSession(e.target.value)}
                placeholder="colab-llm"
                className="font-mono text-xs"
              />
            </div>

            <div className="flex items-center justify-between gap-2 rounded-md border border-[#2E373E] bg-[#080B0E] px-3 py-2 text-[11px] text-[#B8C4CD]">
              <span>
                Armazenamento de segredos:{" "}
                <strong className="text-[#E4E9EE]">{backendLabel}</strong>
              </span>
              <span className="font-mono text-[#64748B]">
                v{__APP_VERSION__}
              </span>
            </div>

            {error && (
              <p className="text-xs text-[#F87171]">{error}</p>
            )}
          </div>

          <DialogFooter>
            <Button
              type="button"
              variant="secondary"
              onClick={() => onOpenChange(false)}
            >
              Cancelar
            </Button>
            <Button type="submit" disabled={saving}>
              {saving ? "Salvando..." : "Salvar configurações"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
