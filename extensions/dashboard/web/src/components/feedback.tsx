import { RefreshCcw } from "lucide-react";
import { Button } from "@/components/ui/button";

export function Loading({ label }: { label: string }) {
  return (
    <div role="status" className="grid animate-pulse gap-3 motion-reduce:animate-none">
      <span className="sr-only">{label}</span>
      <div className="h-3 w-28 rounded-xs bg-muted" />
      <div className="h-8 w-2/3 rounded-xs bg-muted" />
      <div className="h-3 w-1/2 rounded-xs bg-muted" />
    </div>
  );
}

export function Trouble({ error, retry }: { error: Error; retry: () => void }) {
  return (
    <div role="alert" className="flex flex-wrap items-center gap-4 text-sm">
      <span className="text-destructive">{error.message || "Harness didn’t respond."}</span>
      <Button type="button" size="sm" variant="outline" onClick={retry}>
        <RefreshCcw aria-hidden /> Try again
      </Button>
    </div>
  );
}
