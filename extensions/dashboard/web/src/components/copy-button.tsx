import { useEffect, useState } from "react";
import { Check, Copy } from "lucide-react";
import { Button } from "@/components/ui/button";

type CopyButtonProps = { text: string; label: string; compact?: boolean };

export function CopyButton({ text, label, compact = false }: CopyButtonProps) {
  const [status, setStatus] = useState<"idle" | "copied" | "failed">("idle");
  useEffect(() => {
    if (status === "idle") return;
    const handle = window.setTimeout(() => setStatus("idle"), 2_500);
    return () => window.clearTimeout(handle);
  }, [status]);
  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setStatus("copied");
    } catch {
      setStatus("failed");
    }
  }
  const caption = status === "copied" ? "Copied" : label;
  return (
    <>
      <Button
        type="button"
        variant={compact ? "ghost" : "default"}
        size={compact ? "icon" : "lg"}
        onClick={copy}
        className={compact ? "size-8 shrink-0" : "h-12 w-full text-base"}
        title={caption}
        aria-label={caption}
      >
        {status === "copied" ? <Check aria-hidden /> : <Copy aria-hidden />}
        {!compact && caption}
      </Button>
      <span role="status" className={status === "failed" ? "text-sm text-destructive" : "sr-only"}>
        {status === "copied" && "Copied"}
        {status === "failed" && "Select and copy the text manually."}
      </span>
    </>
  );
}
