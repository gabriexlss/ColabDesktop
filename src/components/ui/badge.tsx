import * as React from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-semibold transition-colors",
  {
    variants: {
      variant: {
        default: "border-[#8ED5FF]/40 bg-[#8ED5FF]/15 text-[#8ED5FF]",
        offline: "border-[#64748B]/40 bg-[#64748B]/15 text-[#CBD5E1]",
        loading: "border-[#F59E0B]/40 bg-[#F59E0B]/15 text-[#FBBF24]",
        online: "border-[#22C55E]/40 bg-[#22C55E]/15 text-[#4ADE80]",
        danger: "border-[#EF4444]/40 bg-[#EF4444]/15 text-[#F87171]",
        outline: "border-[#2E373E] bg-[#14191E] text-[#B8C4CD]",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  },
);

export interface BadgeProps
  extends React.HTMLAttributes<HTMLDivElement>,
    VariantProps<typeof badgeVariants> {}

function Badge({ className, variant, ...props }: BadgeProps) {
  return (
    <div className={cn(badgeVariants({ variant }), className)} {...props} />
  );
}

export { Badge, badgeVariants };
