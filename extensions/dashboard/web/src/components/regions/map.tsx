import { useId } from "react";
import { ArrowDown, ArrowRight } from "lucide-react";
import type { Region } from "@/lib/operations";

export const measures = { mspt: "Tick time", players: "Players", workerMs: "Worker load" };
export type Measure = keyof typeof measures;

export function reading(region: Region, measure: Measure) {
  return measure === "players" ? String(region.players) : region[measure].toFixed(2) + " ms";
}

const palette = ["#d4e6cf", "#91c3a9", "#54a28a", "#ebc264", "#eb8738", "#c74520"];

export function color(region: Region, measure: Measure, peak: number) {
  const ratio = peak > 0 ? Math.max(0, region[measure]) / peak : 0;
  // Give small differences below the 50 ms tick budget more room on the scale.
  const weight = measure === "mspt" ? Math.sqrt(ratio) : ratio;
  return palette[Math.min(palette.length - 1, Math.round(weight * (palette.length - 1)))];
}

const width = 660;
const height = 328;

function frame(regions: Region[]) {
  let x0 = Infinity,
    x1 = -Infinity,
    z0 = Infinity,
    z1 = -Infinity;
  for (const region of regions) {
    for (const { x, z } of region.chunks) {
      x0 = Math.min(x0, x);
      z0 = Math.min(z0, z);
      x1 = Math.max(x1, x);
      z1 = Math.max(z1, z);
    }
  }
  if (!Number.isFinite(x0)) return null;
  const columns = x1 - x0 + 1;
  const rows = z1 - z0 + 1;
  const step = Math.min(52, (width - 30) / columns, (height - 30) / rows);
  const left = (width - columns * step) / 2;
  const top = (height - rows * step) / 2;
  return {
    x0,
    x1,
    z0,
    z1,
    step,
    px: (x: number) => left + (x - x0) * step,
    py: (z: number) => top + (z - z0) * step,
  };
}

interface RegionMapProps {
  regions: Region[];
  selected: Region;
  measure: Measure;
  peak: number;
  select: (region: Region) => void;
}

export function RegionMap({ regions, selected, measure, peak, select }: RegionMapProps) {
  const grid = useId();
  const view = frame(regions);
  if (!view) {
    return (
      <p className="grid min-h-60 place-items-center p-8 text-center text-muted-foreground">
        No chunk coordinates reported for this dimension. Select a region from the list.
      </p>
    );
  }
  const side = Math.max(4, view.step * 0.92);
  const inset = (view.step - side) / 2;
  return (
    <figure className="flex flex-col gap-3 bg-card p-4">
      <div className="flex flex-wrap justify-between gap-3 font-mono text-xs text-muted-foreground">
        <span className="inline-flex items-center gap-1">
          X <ArrowRight size={13} aria-hidden /> {view.x0} … {view.x1}
        </span>
        <span className="inline-flex items-center gap-1">
          Z <ArrowDown size={13} aria-hidden /> {view.z0} … {view.z1}
        </span>
      </div>
      <svg
        viewBox={"0 0 " + width + " " + height}
        aria-hidden
        className="w-full grow rounded-md border bg-background"
      >
        <defs>
          <pattern id={grid} width={16} height={16} patternUnits="userSpaceOnUse">
            <path d="M16 0H0V16" fill="none" stroke="var(--border)" />
          </pattern>
        </defs>
        <rect width={width} height={height} fill={"url(#" + grid + ")"} />
        {regions.map((region) => (
          <g
            key={region.id}
            className="cursor-pointer hover:brightness-90"
            fill={color(region, measure, peak)}
            stroke={selected.id === region.id ? "var(--foreground)" : "transparent"}
            strokeWidth={Math.min(2, side / 6)}
            onClick={() => select(region)}
          >
            {region.chunks.map(({ x, z, entities }) => (
              <rect
                key={x + "," + z}
                x={view.px(x) + inset}
                y={view.py(z) + inset}
                width={side}
                height={side}
                rx={Math.min(2, side / 8)}
              >
                <title>
                  Region {region.id} · {reading(region, measure)} · Chunk {x}, {z} · {entities}{" "}
                  entities
                </title>
              </rect>
            ))}
          </g>
        ))}
      </svg>
      <figcaption className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
        <span>Outlined chunks belong to the selected region.</span>
        <span className="inline-flex items-center gap-2 font-mono">
          0
          <span className="flex gap-px" aria-hidden>
            {palette.map((value) => (
              <span key={value} className="h-2.5 w-4" style={{ backgroundColor: value }} />
            ))}
          </span>
          {measure === "mspt" ? "50+ ms" : measure === "workerMs" ? peak.toFixed(2) + " ms" : peak}
        </span>
      </figcaption>
    </figure>
  );
}
