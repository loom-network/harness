import { useEffect, useState } from "react";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { Box, Signal } from "lucide-react";
import { api } from "@/api";
import { Loading } from "@/components/feedback";
import { useNetwork } from "@/components/network";
import type { ListingPreview, ServerList } from "@/lib/server-list";

const colors: Record<string, string> = {
  black: "#000000", dark_blue: "#0000aa", dark_green: "#00aa00", dark_aqua: "#00aaaa",
  dark_red: "#aa0000", dark_purple: "#aa00aa", gold: "#ffaa00", gray: "#aaaaaa",
  dark_gray: "#555555", blue: "#5555ff", green: "#55ff55", aqua: "#55ffff",
  red: "#ff5555", light_purple: "#ff55ff", yellow: "#ffff55", white: "#ffffff",
};

function Line({ runs, width, stretch }: { runs: ListingPreview["motd"][number]; width: number; stretch?: boolean }) {
  let cursor = 0;
  return (
    <svg
      role="img"
      aria-label={runs.map(({ text }) => text).join("").trim() || "Empty line"}
      viewBox={`0 0 ${width} 11`}
      width={width}
      height={11}
      className={"block max-w-full overflow-visible font-[Pixelify_Sans_Variable] text-[10px]" + (stretch ? " h-auto w-full" : "")}
    >
      {runs.map((run, index) => {
        const x = cursor;
        cursor += run.pixels;
        if (!run.text.trim() || !run.pixels) return null;
        const style = [run.underlined && "underline", run.strikethrough && "line-through"].filter(Boolean);
        return (
          <text key={index} x={x} y={8} textLength={run.pixels} lengthAdjust="spacingAndGlyphs"
            xmlSpace="preserve" fontWeight={run.bold ? 700 : 400} fontStyle={run.italic ? "italic" : "normal"}
            textDecoration={style.join(" ")} fill={colors[run.color ?? ""] ?? run.color ?? "#ffffff"}
            className="drop-shadow-[0.8px_0.8px_0_#000]">
            {run.text}
          </text>
        );
      })}
    </svg>
  );
}

function ServerRow({ data }: { data: ListingPreview }) {
  const [showPlayers, setShowPlayers] = useState(false);
  return (
    <div className="overflow-x-auto rounded-md border border-stone-600 bg-[#211911] p-3 text-white">
      <div className="min-w-0 font-[Pixelify_Sans_Variable]">
        <div className="flex gap-2">
          <div className="grid size-8 shrink-0 place-items-center border border-stone-600 bg-stone-800 text-stone-400">
            <Box size={19} aria-hidden />
          </div>
          <div className="min-w-0 flex-1">
            <div className="mb-0.5 flex min-w-0 items-center justify-between gap-2 text-sm drop-shadow-[1px_1px_0_#000]">
              <span className="truncate">Minecraft Server</span>
              <div className="flex shrink-0 items-center gap-1 text-stone-300">
                <button type="button" aria-label={`Player count preview, ${data.online} of ${data.max}`}
                  aria-expanded={showPlayers} onClick={() => setShowPlayers(!showPlayers)}
                  className="rounded-xs px-1 focus-visible:outline-2 hover:bg-white/10">
                  {data.online}/{data.max}
                </button>
                <Signal size={14} className="text-green-400" aria-hidden />
              </div>
            </div>
            {data.motd.map((runs, index) => <Line key={index} runs={runs} width={data.motdWidth} stretch />)}
          </div>
        </div>
        {showPlayers && (
          <div aria-label="Player count hover preview" className="mt-2 ml-auto w-fit max-w-full rounded-xs border border-violet-900 bg-[#140c17] p-1.5 text-sm">
            {data.sample.length ? data.sample.map((runs, index) => (
              <Line key={index} runs={runs} width={data.sampleWidth} />
            )) : <span className="px-1 text-stone-300">No custom hover rows</span>}
          </div>
        )}
      </div>
    </div>
  );
}

export function ServerListPreview({ draft }: { draft: ServerList }) {
  const { viewer } = useNetwork();
  const [displayed, setDisplayed] = useState(draft);
  useEffect(() => {
    const timeout = window.setTimeout(() => setDisplayed(draft), 200);
    return () => window.clearTimeout(timeout);
  }, [draft]);
  const query = useQuery({
    queryKey: ["server-list-preview", viewer.id, displayed],
    queryFn: ({ signal }) => api.previewServerList(displayed, signal),
    placeholderData: keepPreviousData,
    refetchOnWindowFocus: false,
    retry: false,
    gcTime: 0,
  });
  return (
    <section className="min-w-0 space-y-3" aria-label="Minecraft server list preview">
      <h3 className="font-medium">Minecraft preview</h3>
      {query.isPending && <Loading label="Rendering server list preview" />}
      {query.error && <p className="text-sm text-destructive" role="status">{query.error.message}</p>}
      {query.data && <ServerRow data={query.data} />}
    </section>
  );
}
