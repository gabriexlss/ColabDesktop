import { useState } from "react";
import { Check, Copy, Gauge } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import type { TestApiResult } from "@/types/bridge";

interface EndpointCardProps {
  endpointUrl: string | null;
  testingApi: boolean;
  apiTestResult: TestApiResult | null;
  onTestApi: () => void;
}

export function EndpointCard({
  endpointUrl,
  testingApi,
  apiTestResult,
  onTestApi,
}: EndpointCardProps) {
  const [copied, setCopied] = useState(false);

  const handleCopy = () => {
    if (!endpointUrl) return;
    navigator.clipboard?.writeText(endpointUrl).catch(() => {});
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1500);
  };

  return (
    <Card>
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 space-y-0 pb-4">
        <div>
          <CardTitle>Endpoint / API Pronta</CardTitle>
          <CardDescription>
            Compatível com OpenAI • Rede privada Tailscale
          </CardDescription>
        </div>

        {apiTestResult?.ok ? (
          <Badge variant="online" className="font-mono tabular-nums">
            OK • {apiTestResult.tokensPerSec.toFixed(1)} tok/s
          </Badge>
        ) : apiTestResult && !apiTestResult.ok ? (
          <Badge variant="danger">Falha no teste</Badge>
        ) : endpointUrl ? (
          <Badge variant="online">Pronto</Badge>
        ) : (
          <Badge variant="offline">Aguardando VM</Badge>
        )}
      </CardHeader>

      <CardContent className="flex flex-col gap-3">
        <Input
          readOnly
          value={endpointUrl ?? "http://<ip-tailscale>:8080/v1"}
          aria-label="Endereço da API compatível com OpenAI"
          className={
            endpointUrl
              ? "select-all font-mono text-xs text-[#8ED5FF]"
              : "font-mono text-xs text-[#64748B]"
          }
        />

        <div className="flex flex-wrap items-center gap-2 border-t border-[#2E373E] pt-3">
          <Button
            variant="secondary"
            size="sm"
            className="flex-1"
            disabled={!endpointUrl}
            onClick={handleCopy}
          >
            {copied ? (
              <Check className="h-3.5 w-3.5 text-[#4ADE80]" aria-hidden="true" />
            ) : (
              <Copy className="h-3.5 w-3.5" aria-hidden="true" />
            )}
            {copied ? "Copiado!" : "Copiar URL"}
          </Button>

          <Button
            variant="accent"
            size="sm"
            className="flex-1"
            disabled={!endpointUrl || testingApi}
            onClick={onTestApi}
          >
            <Gauge className="h-3.5 w-3.5" aria-hidden="true" />
            {testingApi ? "Testando..." : "Testar API"}
          </Button>
        </div>

        {apiTestResult && (
          <div className="rounded-md border border-[#2E373E] bg-[#080B0E] p-3 text-xs">
            {apiTestResult.ok ? (
              <div className="space-y-1.5">
                <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-[11px] text-[#B8C4CD]">
                  <span>{apiTestResult.model}</span>
                  <span className="tabular-nums text-[#4ADE80]">
                    {apiTestResult.completionTokens} tokens •{" "}
                    {apiTestResult.latencyMs}ms •{" "}
                    {apiTestResult.tokensPerSec.toFixed(1)} tok/s
                  </span>
                </div>
                <p className="whitespace-pre-wrap text-[#E4E9EE]">
                  {apiTestResult.responseText || "(resposta vazia)"}
                </p>
              </div>
            ) : (
              <p className="font-mono text-[#F87171]">
                {apiTestResult.error ?? `HTTP ${apiTestResult.statusCode}`}
              </p>
            )}
          </div>
        )}
      </CardContent>
    </Card>
  );
}
