import { Link } from "@tanstack/react-router";
import { cn } from "@/lib/utils";

export function Brand({ className }: { className?: string }) {
  return (
    <Link
      to="/"
      className={cn(
        "inline-flex items-center gap-2 font-semibold tracking-[-0.055em] text-[1.4rem]",
        className,
      )}
    >
      <img width="28" height="28" src="/mark.svg" alt="" />
      Harness
    </Link>
  );
}
