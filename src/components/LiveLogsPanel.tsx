import { useEffect, useRef, useState } from "react";
import { Check, ChevronDown, Copy, Terminal, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import type { LogEntry } from "@/types/bridge";
import { cn } from "@/lib/utils";

interface LiveLogsPanelProps {
  logs: LogEntry[];
  onClear: () => void;
}

function sourceColor(source: string, level: string): string {
  if (level === "error" || level === "stderr") return "text-[#F87171]";
  if (level === "success") return "text-[#4ADE80]";
  if (source === "gpu" || source === "health" || source === "server") {
    return "text-[#4ADE80]";
  }
  if (source === "tailscale" || source === "llama.cpp" || source === "vLLM" || source === "hf") {
    return "text-[#8ED5FF]";
  }
  return "text-[#FFC176]";
}

export function LiveLogsPanel({ logs, onClear }: LiveLogsPanelProps) {
  const [expanded, setExpanded] = useState(true);
  const [copied, setCopied] = useState(false);
  const [autoScroll, setAutoScroll] = useState(true);
  const scrollRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!expanded || !autoScroll || !scrollRef.current) return;
    scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
  }, [logs, expanded, autoScroll]);

  const handleScroll = () => {
    const el = scrollRef.current;
    if (!el) return;
    const distance = el.scrollHeight - el.scrollTop - el.clientHeight;
    setAutoScroll(distance < 48);
  };

  const handleCopyLogs = () => {
    const text = logs
      .map((l) => `[${l.timestamp}] [${l.source}] ${l.message}`)
      .join("\n");
    navigator.clipboard?.writeText(text).catch(() => {});
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1500);
  };

  return (
    <Card className="overflow-hidden">
      <div className="flex items-center justify-between gap-2 border-b border-[#2E373E] px-4 py-3">
        <div className="flex items-center gap-2">
          <Terminal className="h-4 w-4 text-[#B8C4CD]" aria-hidden="true" />
          <h2 className="font-headline text-sm font-bold text-[#E4E9EE]">
            Logs ao vivo
          </h2>
          {!autoScroll && expanded && (
            <span className="rounded bg-[#252B32] px-1.5 py-0.5 text-[10px] font-medium text-[#FFC176]">
              pausado
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <Button variant="outline" size="sm" onClick={onClear} className="h-7 px-2.5 text-[11px]">
            <Trash2 className="h-3 w-3" aria-hidden="true" />
            Limpar
          </Button>
          <Button variant="outline" size="sm" onClick={handleCopyLogs} className="h-7 px-2.5 text-[11px]">
            {copied ? (
              <Check className="h-3 w-3 text-[#4ADE80]" aria-hidden="true" />
            ) : (
              <Copy className="h-3 w-3" aria-hidden="true" />
            )}
            {copied ? "Copiado" : "Copiar log"}
          </Button>
          <Button
            variant="outline"
            size="icon"
            className="h-7 w-7"
            aria-expanded={expanded}
            aria-label={expanded ? "Recolher logs" : "Expandir logs"}
            onClick={() => setExpanded((v) => !v)}
          >
            <ChevronDown
              className={cn(
                "h-3.5 w-3.5 transition-transform",
                !expanded && "-rotate-90",
              )}
              aria-hidden="true"
            />
          </Button>
        </div>
      </div>

      {expanded && (
        <div
          ref={scrollRef}
          onScroll={handleScroll}
          className="terminal-scroll flex h-[340px] flex-col gap-1.5 overflow-y-auto bg-[#080B0E] p-4 font-mono text-xs leading-relaxed text-[#B8C4CD]"
        >
          {logs.map((entry) => (
            <p key={entry.id} className="break-words">
              <span className="tabular-nums text-[#64748B]">
                [{entry.timestamp}]
              </span>{" "}
              <span className={sourceColor(entry.source, entry.level)}>
                [{entry.source}]
              </span>{" "}
              <span
                className={
                  entry.level === "error"
                    ? "text-[#FCA5A5]"
                    : entry.level === "success"
                      ? "text-[#E4E9EE]"
                      : "text-[#CBD5E1]"
                }
              >
                {entry.message}
              </span>
            </p>
          ))}
        </div>
      )}
    </Card>
  );
}
