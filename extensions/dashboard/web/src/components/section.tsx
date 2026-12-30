import type { ReactNode } from "react";
import { useEffect } from "react";
import { RefreshCw } from "lucide-react";
import { formatTime } from "@/lib/format";
import { Button } from "./ui/button";

type HeadingProps = {
  title: string;
  time: number;
  refresh: () => void;
  children?: ReactNode;
};

export function PageHeading({ title, time, refresh, children }: HeadingProps) {
  useEffect(() => {
    document.title = title + " · Harness";
    return () => {
      document.title = "Harness";
    };
  }, [title]);
  return (
    <div className="flex items-center justify-between gap-4 pb-6 pt-8 md:pt-11">
      <h1 className="text-[1.8rem] sm:text-[2.25rem] font-semibold leading-tight tracking-[-.045em]">
        {title}
      </h1>
      <div className="flex shrink-0 items-center gap-2">
        <span className="hidden sm:inline text-sm text-muted-foreground">
          Updated <time className="text-xs font-mono">{formatTime(time)}</time>
        </span>
        <Button
          type="button"
          aria-label="Refresh data"
          title="Refresh data"
          size="icon"
          variant="ghost"
          onClick={refresh}
        >
          <RefreshCw aria-hidden />
        </Button>
        {children}
      </div>
    </div>
  );
}
