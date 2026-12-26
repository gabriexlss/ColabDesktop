import * as React from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-md text-sm font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-1 focus-visible:ring-offset-background disabled:pointer-events-none disabled:opacity-45 cursor-pointer",
  {
    variants: {
      variant: {
        default:
          "bg-[#8ED5FF] text-[#00354A] hover:bg-[#38BDF8]",
        destructive:
          "bg-[#EF4444] text-white hover:bg-[#dc2626]",
        outline:
          "border border-[#2E373E] bg-[#14191E] text-[#E4E9EE] hover:bg-[#252B32] hover:border-[#8ED5FF]/50",
        secondary:
          "border border-[#2E373E] bg-[#252B32] text-[#E4E9EE] hover:bg-[#30363E]",
        accent:
          "border border-[#8ED5FF]/40 bg-[#8ED5FF]/15 text-[#8ED5FF] hover:bg-[#8ED5FF]/25",
        ghost:
          "text-[#B8C4CD] hover:bg-[#252B32] hover:text-[#E4E9EE]",
      },
      size: {
        default: "h-10 px-4 py-2",
        sm: "h-8 rounded-md px-3 text-xs",
        lg: "h-11 rounded-md px-5 text-sm",
        icon: "h-9 w-9",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  },
);

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, asChild = false, ...props }, ref) => {
    const Comp = asChild ? Slot : "button";
    return (
      <Comp
        className={cn(buttonVariants({ variant, size, className }))}
        ref={ref}
        {...props}
      />
    );
  },
);
Button.displayName = "Button";

export { Button, buttonVariants };
