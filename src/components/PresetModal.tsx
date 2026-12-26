import { useEffect, useState } from "react";
import { Trash2 } from "lucide-react";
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
import {
  GPU_OPTIONS,
  type EngineType,
  type GpuType,
  type KvCacheType,
  type ModelPreset,
} from "@/types/bridge";

interface PresetModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  editingPreset: ModelPreset | null;
  onSave: (preset: ModelPreset) => Promise<void>;
  onDelete: (presetId: string) => Promise<void>;
}

export function PresetModal({
  open,
  onOpenChange,
  editingPreset,
  onSave,
  onDelete,
}: PresetModalProps) {
  const [name, setName] = useState("");
  const [gpu, setGpu] = useState<GpuType>("a100_40");
  const [engine, setEngine] = useState<EngineType>("llama-server");
  const [modelId, setModelId] = useState("");
  const [ctxSize, setCtxSize] = useState("32768");
  const [kvCacheType, setKvCacheType] = useState<KvCacheType>("q8_0");
  const [loraUrl, setLoraUrl] = useState("");
  const [port, setPort] = useState("8080");
  const [note, setNote] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    if (editingPreset) {
      setName(editingPreset.name);
      setGpu(editingPreset.gpu);
      setEngine(editingPreset.engine);
      setModelId(editingPreset.modelId);
      setCtxSize(String(editingPreset.ctxSize));
      setKvCacheType(editingPreset.kvCacheType);
      setLoraUrl(editingPreset.loraUrl);
      setPort(String(editingPreset.port));
      setNote(editingPreset.note);
    } else {
      setName("");
      setGpu("a100_40");
      setEngine("llama-server");
      setModelId("");
      setCtxSize("32768");
      setKvCacheType("q8_0");
      setLoraUrl("");
      setPort("8080");
      setNote("");
    }
  }, [open, editingPreset]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !modelId.trim()) return;
    setSaving(true);
    try {
      const id =
        editingPreset?.id ??
        `preset-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
      await onSave({
        id,
        name: name.trim(),
        gpu,
        engine,
        modelId: modelId.trim(),
        ctxSize: Math.max(512, Number(ctxSize) || 32768),
        kvCacheType,
        loraUrl: loraUrl.trim(),
        port: Math.min(65535, Math.max(1024, Number(port) || 8080)),
        note: note.trim(),
      });
      onOpenChange(false);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <form onSubmit={handleSubmit}>
          <DialogHeader>
            <DialogTitle>
              {editingPreset ? "Editar preset" : "Novo preset"}
            </DialogTitle>
            <DialogDescription>
              Salve GPU, motor e hiperparâmetros para preencher tudo com 1 clique.
            </DialogDescription>
          </DialogHeader>

          <div className="grid grid-cols-1 gap-3.5 px-6 py-5 sm:grid-cols-2">
            <div className="space-y-1.5 sm:col-span-2">
              <Label htmlFor="preset-name">Nome do preset</Label>
              <Input
                id="preset-name"
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="Ex.: Qwen4-35B-A3B Q8_0"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="preset-gpu">GPU recomendada</Label>
              <Select value={gpu} onValueChange={(v) => setGpu(v as GpuType)}>
                <SelectTrigger id="preset-gpu">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {GPU_OPTIONS.map((g) => (
                    <SelectItem key={g.id} value={g.id}>
                      {g.label} ({g.vram})
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="preset-engine">Motor</Label>
              <Select
                value={engine}
                onValueChange={(v) => setEngine(v as EngineType)}
              >
                <SelectTrigger id="preset-engine">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="llama-server">llama-server</SelectItem>
                  <SelectItem value="vllm">vLLM</SelectItem>
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1.5 sm:col-span-2">
              <Label htmlFor="preset-model">MODEL_ID (Hugging Face)</Label>
              <Input
                id="preset-model"
                required
                value={modelId}
                onChange={(e) => setModelId(e.target.value)}
                placeholder="org/modelo-GGUF:Q8_0"
                className="font-mono text-xs"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="preset-ctx">CTX_SIZE</Label>
              <Input
                id="preset-ctx"
                type="number"
                value={ctxSize}
                onChange={(e) => setCtxSize(e.target.value)}
                className="font-mono text-xs"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="preset-kv">KV_CACHE_TYPE</Label>
              <Select
                value={kvCacheType}
                onValueChange={(v) => setKvCacheType(v as KvCacheType)}
              >
                <SelectTrigger id="preset-kv" className="font-mono text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="f16">f16</SelectItem>
                  <SelectItem value="q8_0">q8_0</SelectItem>
                  <SelectItem value="q4_0">q4_0</SelectItem>
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="preset-lora">LORA_URL (opcional)</Label>
              <Input
                id="preset-lora"
                value={loraUrl}
                onChange={(e) => setLoraUrl(e.target.value)}
                placeholder="https://..."
                className="font-mono text-xs"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="preset-port">PORT</Label>
              <Input
                id="preset-port"
                type="number"
                value={port}
                onChange={(e) => setPort(e.target.value)}
                className="font-mono text-xs"
              />
            </div>

            <div className="space-y-1.5 sm:col-span-2">
              <Label htmlFor="preset-note">Observação (opcional)</Label>
              <Input
                id="preset-note"
                value={note}
                onChange={(e) => setNote(e.target.value)}
                placeholder="Ex.: Melhor desempenho em A100 80GB"
              />
            </div>
          </div>

          <DialogFooter className="justify-between">
            <div>
              {editingPreset && (
                <Button
                  type="button"
                  variant="outline"
                  className="border-[#EF4444]/40 text-[#F87171] hover:bg-[#EF4444]/15"
                  onClick={async () => {
                    await onDelete(editingPreset.id);
                    onOpenChange(false);
                  }}
                >
                  <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                  Excluir
                </Button>
              )}
            </div>
            <div className="flex items-center gap-2">
              <Button
                type="button"
                variant="secondary"
                onClick={() => onOpenChange(false)}
              >
                Cancelar
              </Button>
              <Button type="submit" disabled={saving}>
                {saving ? "Salvando..." : "Salvar preset"}
              </Button>
            </div>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
