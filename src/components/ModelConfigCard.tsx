import { useState } from "react";
import {
  ArrowLeftRight,
  ChevronDown,
  Pencil,
  Plus,
} from "lucide-react";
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
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import type {
  EngineType,
  KvCacheType,
  ModelPreset,
} from "@/types/bridge";
import { cn } from "@/lib/utils";

interface ModelConfigCardProps {
  presets: ModelPreset[];
  activePresetId: string | null;
  engine: EngineType;
  modelId: string;
  ctxSize: number;
  kvCacheType: KvCacheType;
  loraUrl: string;
  port: number;
  hasActiveVm: boolean;
  isBusy: boolean;
  onEngineChange: (engine: EngineType) => void;
  onModelIdChange: (val: string) => void;
  onCtxSizeChange: (val: number) => void;
  onKvCacheTypeChange: (val: KvCacheType) => void;
  onLoraUrlChange: (val: string) => void;
  onPortChange: (val: number) => void;
  onApplyPreset: (preset: ModelPreset) => void;
  onNewPreset: () => void;
  onEditPreset: (preset: ModelPreset) => void;
  onHotSwap: () => void;
}

export function ModelConfigCard({
  presets,
  activePresetId,
  engine,
  modelId,
  ctxSize,
  kvCacheType,
  loraUrl,
  port,
  hasActiveVm,
  isBusy,
  onEngineChange,
  onModelIdChange,
  onCtxSizeChange,
  onKvCacheTypeChange,
  onLoraUrlChange,
  onPortChange,
  onApplyPreset,
  onNewPreset,
  onEditPreset,
  onHotSwap,
}: ModelConfigCardProps) {
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const showsHfPrefixNotice = /^(https?:\/\/)?(www\.)?hf\.co\//i.test(
    modelId.trim(),
  );

  return (
    <Card>
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3 space-y-0 pb-4">
        <div>
          <CardTitle>Modelo (Hugging Face) e Motor</CardTitle>
          <CardDescription>
            Escolha entre llama-server (GGUF) ou vLLM (FP8/BF16 Safetensors)
          </CardDescription>
        </div>

        <Tabs
          value={engine}
          onValueChange={(val) => onEngineChange(val as EngineType)}
        >
          <TabsList aria-label="Motor de inferência">
            <TabsTrigger value="llama-server">llama-server</TabsTrigger>
            <TabsTrigger value="vllm">vLLM</TabsTrigger>
          </TabsList>
        </Tabs>
      </CardHeader>

      <CardContent className="flex flex-col gap-4">
        {/* Saved presets */}
        <div className="space-y-2">
          <span className="text-xs font-semibold text-[#B8C4CD]">
            Presets salvos
          </span>
          <div className="flex flex-wrap items-center gap-2">
            {presets.map((preset) => {
              const active = activePresetId === preset.id;
              return (
                <div
                  key={preset.id}
                  className={cn(
                    "group inline-flex items-center overflow-hidden rounded-full border transition-colors",
                    active
                      ? "border-[#8ED5FF] bg-[#8ED5FF]/15 text-[#8ED5FF]"
                      : "border-[#2E373E] bg-[#14191E] text-[#E4E9EE] hover:border-[#8ED5FF]/55",
                  )}
                >
                  <button
                    type="button"
                    onClick={() => onApplyPreset(preset)}
                    title={preset.note || preset.modelId}
                    className="px-3 py-1 font-mono text-xs cursor-pointer"
                  >
                    {preset.name}
                  </button>
                  <button
                    type="button"
                    onClick={() => onEditPreset(preset)}
                    aria-label={`Editar preset ${preset.name}`}
                    className={cn(
                      "pr-2.5 pl-1 py-1 opacity-60 transition-opacity hover:opacity-100 cursor-pointer",
                      active ? "text-[#8ED5FF]" : "text-[#87929A]",
                    )}
                  >
                    <Pencil className="h-3 w-3" aria-hidden="true" />
                  </button>
                </div>
              );
            })}

            <button
              type="button"
              onClick={onNewPreset}
              className="inline-flex items-center gap-1 rounded-full border border-dashed border-[#87929A] px-3 py-1 text-xs font-semibold text-[#B8C4CD] transition-colors hover:border-[#8ED5FF] hover:text-[#E4E9EE] cursor-pointer"
            >
              <Plus className="h-3.5 w-3.5" aria-hidden="true" />
              Novo preset
            </button>
          </div>
        </div>

        {/* Model ID */}
        <div className="space-y-1.5">
          <Label htmlFor="model-id-input">
            MODEL_ID (Hugging Face)
          </Label>
          <Input
            id="model-id-input"
            value={modelId}
            onChange={(e) => onModelIdChange(e.target.value)}
            placeholder={
              engine === "llama-server"
                ? "org/modelo-GGUF:Q8_0"
                : "org/modelo-FP8"
            }
            className="font-mono text-xs"
          />
          {showsHfPrefixNotice && (
            <p className="text-[11px] text-[#FFC176]">
              O prefixo <code className="font-mono">hf.co/</code> será removido
              automaticamente antes de iniciar o motor.
            </p>
          )}
        </div>

        {/* Collapsible Advanced Options */}
        <Collapsible
          open={advancedOpen}
          onOpenChange={setAdvancedOpen}
          className="rounded-lg border border-[#2E373E] bg-[#14191E]/75"
        >
          <CollapsibleTrigger asChild>
            <button
              type="button"
              className="flex w-full items-center justify-between px-4 py-3 text-left transition-colors hover:text-[#8ED5FF] cursor-pointer"
            >
              <span className="flex items-center gap-2 text-xs font-semibold">
                <ChevronDown
                  className={cn(
                    "h-4 w-4 transition-transform",
                    advancedOpen && "rotate-180",
                  )}
                  aria-hidden="true"
                />
                Opções avançadas
              </span>
              <span className="font-mono text-[11px] text-[#B8C4CD]">
                ctx {ctxSize} • KV {kvCacheType} • :{port}
              </span>
            </button>
          </CollapsibleTrigger>

          <CollapsibleContent className="border-t border-[#2E373E] px-4 pb-4 pt-3">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="ctx-size-input">CTX_SIZE</Label>
                <Select
                  value={String(ctxSize)}
                  onValueChange={(v) => onCtxSizeChange(Number(v))}
                >
                  <SelectTrigger id="ctx-size-input" className="font-mono text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="8192">8192</SelectItem>
                    <SelectItem value="16384">16384</SelectItem>
                    <SelectItem value="32768">32768 (padrão)</SelectItem>
                    <SelectItem value="65536">65536</SelectItem>
                    <SelectItem value="131072">131072</SelectItem>
                  </SelectContent>
                </Select>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="kv-cache-select">KV_CACHE_TYPE</Label>
                <Select
                  value={kvCacheType}
                  disabled={engine !== "llama-server"}
                  onValueChange={(v) => onKvCacheTypeChange(v as KvCacheType)}
                >
                  <SelectTrigger id="kv-cache-select" className="font-mono text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="f16">f16 (sem flags -ctk/-ctv)</SelectItem>
                    <SelectItem value="q8_0">q8_0</SelectItem>
                    <SelectItem value="q4_0">q4_0</SelectItem>
                  </SelectContent>
                </Select>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="lora-url-input">LORA_URL (opcional)</Label>
                <Input
                  id="lora-url-input"
                  value={loraUrl}
                  disabled={engine !== "llama-server"}
                  onChange={(e) => onLoraUrlChange(e.target.value)}
                  placeholder="https://huggingface.co/.../lora.gguf"
                  className="font-mono text-xs"
                />
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="port-input">PORT</Label>
                <Input
                  id="port-input"
                  type="number"
                  min={1024}
                  max={65535}
                  value={port}
                  onChange={(e) =>
                    onPortChange(
                      Math.min(65535, Math.max(1024, Number(e.target.value) || 8080)),
                    )
                  }
                  className="font-mono text-xs tabular-nums"
                />
              </div>
            </div>
            {engine === "vllm" && (
              <p className="mt-2.5 text-[11px] text-[#87929A]">
                vLLM utiliza <code className="font-mono">--gpu-memory-utilization 0.92</code> e não aplica flags de KV cache/LoRA do llama-server.
              </p>
            )}
          </CollapsibleContent>
        </Collapsible>

        {/* Hot-Swap */}
        <div className="flex justify-end pt-1">
          <Button
            variant="secondary"
            disabled={isBusy || !hasActiveVm}
            onClick={onHotSwap}
          >
            <ArrowLeftRight className="h-4 w-4 text-[#8ED5FF]" aria-hidden="true" />
            Trocar Modelo na Mesma VM
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
