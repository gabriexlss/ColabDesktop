import * as React from "react";
import { cn } from "@/lib/utils";

const Input = React.forwardRef<HTMLInputElement, React.ComponentProps<"input">>(
  ({ className, type, ...props }, ref) => {
    return (
      <input
        type={type}
        className={cn(
          "flex h-9 w-full rounded-md border border-[#2E373E] bg-[#080B0E] px-3 py-1.5 text-sm text-[#E4E9EE] placeholder:text-[#64748B] focus-visible:border-[#8ED5FF] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[#8ED5FF] disabled:cursor-not-allowed disabled:opacity-50",
          className,
        )}
        ref={ref}
        {...props}
      />
    );
  },
);
Input.displayName = "Input";

export { Input };
