import { AlertTriangle } from "lucide-react";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";

interface StopVmDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  sessionName: string;
  onStopOne: () => void;
  onStopAll: () => void;
}

export function StopVmDialog({
  open,
  onOpenChange,
  sessionName,
  onStopOne,
  onStopAll,
}: StopVmDialogProps) {
  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent className="sm:max-w-lg">
        <AlertDialogHeader>
          <AlertDialogTitle className="flex items-center gap-2">
            <AlertTriangle className="h-5 w-5 text-[#EF4444]" aria-hidden="true" />
            Encerrar sessão no Google Colab?
          </AlertDialogTitle>
          <AlertDialogDescription>
            Encerrar a VM interrompe a cobrança de créditos (CCUs) imediatamente.
            Escolha encerrar apenas a sessão{" "}
            <code className="rounded bg-[#080B0E] px-1.5 py-0.5 font-mono text-xs text-[#E4E9EE]">
              {sessionName || "colab-llm"}
            </code>{" "}
            ou todas as sessões ativas (<code className="font-mono text-xs">colab stop --all</code>).
          </AlertDialogDescription>
        </AlertDialogHeader>

        <AlertDialogFooter className="flex-col sm:flex-row sm:justify-end">
          <AlertDialogCancel autoFocus>Cancelar</AlertDialogCancel>
          <Button
            variant="outline"
            className="border-[#EF4444]/50 text-[#F87171] hover:bg-[#EF4444]/15"
            onClick={() => {
              onOpenChange(false);
              onStopAll();
            }}
          >
            Encerrar Todas (--all)
          </Button>
          <Button
            variant="destructive"
            onClick={() => {
              onOpenChange(false);
              onStopOne();
            }}
          >
            Encerrar Sessão
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
