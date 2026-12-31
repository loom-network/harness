import { useMemo, useState } from "react";
import type { Sample, Server, Snapshot } from "@/contract";
import { formatTime } from "@/lib/format";
import { cn } from "@/lib/utils";
import { Button } from "./ui/button";

const labels = { mspt: "Tick time", players: "Players", tps: "TPS" };
type Metric = keyof typeof labels;
type ChartServer = Pick<Server, "id" | "ready" | Metric>;
type ChartSnapshot = Pick<Snapshot, "time" | "history"> & { servers: ChartServer[] };
const inks = ["#c8471b", "#186387", "#30795d", "#986326", "#774c93", "#b83d50"];

function reading(metric: Metric, value: number) {
  switch (metric) {
    case "players":
      return value.toFixed(0);
    case "tps":
      return value.toFixed(1);
    case "mspt":
      return value.toFixed(2) + " ms";
  }
}

function rangeTop(metric: Metric, peak: number) {
  if (metric === "tps") return Math.max(20, Math.ceil(peak));
  if (!peak) return metric === "players" ? 4 : 1;
  const step = Math.pow(10, Math.floor(Math.log10(peak / 4)));
  const interval = [1, 2, 2.5, 5, 10].find((scale) => scale * step * 4 >= peak) ?? 10;
  return 4 * (metric === "players" ? Math.ceil(interval * step) : interval * step);
}

function chartData(data: ChartSnapshot, minutes: number, metric: Metric, cadence: number, live: boolean) {
  const end = data.time;
  const start = end - minutes * 60_000;
  const serverSamples = new Map<string, Sample[]>();
  for (const sample of data.history) {
    if (sample.time < start || sample.time > end) continue;
    const collection = serverSamples.get(sample.server) ?? [];
    collection.push(sample);
    serverSamples.set(sample.server, collection);
  }
  let peak = 0;
  const groups = data.servers.map((server, index) => {
    const samples = serverSamples.get(server.id) ?? [];
    if (live && server.ready) samples.push({ ...server, server: server.id, time: end });
    for (const sample of samples) peak = Math.max(peak, sample[metric]);
    return { server, samples, color: inks[index % inks.length] };
  });
  const top = rangeTop(metric, peak);
  const x = (time: number) => ((time - start) / (end - start)) * 100;
  const y = (value: number) => (1 - value / top) * 100;
  const traces = groups.map(({ server, samples, color }) => {
    let previous = -Infinity;
    const path = samples
      .map((sample) => {
        const point =
          (sample.time - previous > cadence * 2.4 ? "M" : "L") + x(sample.time) + "," + y(sample[metric]);
        previous = sample.time;
        return point;
      })
      .join(" ");
    return { server, samples, color, path };
  });
  return { traces, top, x, y, start, end };
}

function closest(samples: Sample[], time: number, cadence: number) {
  let found: Sample | undefined;
  let distance = cadence * 1.2;
  for (const sample of samples) {
    if (Math.abs(sample.time - time) <= distance) {
      found = sample;
      distance = Math.abs(sample.time - time);
    }
  }
  return found;
}

function Readout({ server, value, color }: { server: ChartServer; value: string; color: string }) {
  return (
    <div className="flex min-w-0 items-center gap-2 font-mono text-xs">
      <span aria-hidden className="h-0.5 w-4 shrink-0" style={{ backgroundColor: color }} />
      <span className="max-w-28 truncate" title={server.id}>
        {server.id}
      </span>
      <span className="text-muted-foreground">{value}</span>
    </div>
  );
}

export function SignalChart({ data, window, cadence = 5_000 }: {
  data: ChartSnapshot;
  window?: number;
  cadence?: number;
}) {
  const [metric, setMetric] = useState<Metric>("mspt");
  const [selected, setMinutes] = useState(5);
  const minutes = window ?? selected;
  const [cursor, setCursor] = useState<number>();
  const { traces, top, start, end, x, y } = useMemo(
    () => chartData(data, minutes, metric, cadence, window === undefined),
    [data, minutes, metric, cadence, window],
  );
  const time = cursor === undefined ? end : Math.min(end, Math.max(start, cursor));
  const position = x(time);
  const focused = traces.map((trace) => ({
    ...trace,
    value: closest(trace.samples, time, cadence)?.[metric],
  }));

  return (
    <section
      className="min-w-0 rounded-lg border bg-card px-4 py-4 sm:px-6 sm:py-5"
      aria-label="Server performance"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div role="group" aria-label="Metric" className="-ml-2 flex flex-wrap">
          {(Object.keys(labels) as Metric[]).map((key) => (
            <Button
              key={key}
              size="sm"
              variant="ghost"
              aria-pressed={key === metric}
              onClick={() => setMetric(key)}
              className="px-2 text-muted-foreground aria-pressed:bg-muted aria-pressed:text-foreground aria-pressed:font-semibold sm:text-sm"
            >
              {labels[key]}
            </Button>
          ))}
        </div>
        {window === undefined && <div
          role="group"
          aria-label="History length"
          className="inline-flex rounded-md border bg-background p-0.5"
        >
          {[1, 5, 15].map((window) => (
            <Button
              key={window}
              variant="ghost"
              size="sm"
              aria-pressed={window === minutes}
              aria-label={window + " minute history"}
              onClick={() => {
                setMinutes(window);
                setCursor(undefined);
              }}
              className="h-6 px-2 font-mono text-[.7rem] text-muted-foreground aria-pressed:bg-card aria-pressed:text-foreground aria-pressed:shadow-xs"
            >
              {window}m
            </Button>
          ))}
        </div>}
      </div>
      <div className="relative mt-7 mr-2 mb-9 ml-9 h-42 has-focus-visible:outline-2 has-focus-visible:outline-offset-4 md:h-47">
        {[0, 1, 2, 3, 4].map((index) => (
          <div
            key={index}
            className="absolute inset-x-0 border-t border-dashed border-border"
            style={{ top: index * 25 + "%" }}
          >
            <span className="absolute -translate-y-1/2 right-[calc(100%+0.55rem)] font-mono text-[.66rem] text-muted-foreground">
              {+((top * (4 - index)) / 4).toFixed(3)}
            </span>
          </div>
        ))}
        <svg
          aria-hidden
          className="absolute inset-0 size-full overflow-visible"
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
        >
          {traces.map(({ server, color, path }) => (
            <path
              key={server.id}
              d={path}
              stroke={color}
              fill="none"
              strokeWidth="1.8"
              vectorEffect="non-scaling-stroke"
              strokeLinejoin="round"
              strokeLinecap="round"
            />
          ))}
        </svg>
        {[0, 1, 2, 3, 4].map((index) => (
          <span
            key={index}
            className={cn(
              "absolute top-[calc(100%+0.5rem)] font-mono text-[.66rem] text-muted-foreground",
              index === 4 ? "-translate-x-full" : index > 0 && "-translate-x-1/2",
              index % 2 > 0 && "hidden sm:block",
            )}
            style={{ left: index * 25 + "%" }}
          >
            {formatTime(start + ((end - start) * index) / 4)}
          </span>
        ))}
        {cursor !== undefined && (
          <div
            className="absolute inset-y-0 border-l border-foreground/40"
            style={{ left: position + "%" }}
          >
            <span
              className={cn(
                "absolute -top-5 rounded-sm bg-foreground px-1.5 py-0.5 font-mono text-[.65rem] text-card",
                position > 85 ? "right-0" : position < 15 ? "left-0" : "-translate-x-1/2",
              )}
            >
              {formatTime(time)}
            </span>
          </div>
        )}
        {focused.map(
          ({ server, value, color }) =>
            value !== undefined && (
              <span
                key={server.id}
                className="absolute size-2 -translate-x-1/2 -translate-y-1/2 rounded-full ring-2 ring-card"
                style={{ backgroundColor: color, top: y(value) + "%", left: position + "%" }}
              />
            ),
        )}
        <input
          type="range"
          min={start}
          max={end}
          value={time}
          step="1000"
          aria-label={labels[metric] + " history"}
          aria-valuetext={
            formatTime(time) +
            " " +
            focused
              .map(
                ({ server, value }) =>
                  server.id + " " + (value === undefined ? "unavailable" : reading(metric, value)),
              )
              .join(", ")
          }
          className="absolute inset-0 h-full w-full cursor-crosshair opacity-0"
          onPointerMove={(event) => {
            const rect = event.currentTarget.getBoundingClientRect();
            setCursor(start + ((event.clientX - rect.left) / rect.width) * (end - start));
          }}
          onChange={(event) => setCursor(event.target.valueAsNumber)}
          onFocus={() => setCursor(end)}
          onPointerLeave={() => setCursor(undefined)}
          onBlur={() => setCursor(undefined)}
        />
      </div>
      <div className="flex max-h-22 flex-wrap gap-x-6 gap-y-2 overflow-y-auto">
        {focused.map(({ server, value, color }) => (
          <Readout
            key={server.id}
            server={server}
            color={color}
            value={value === undefined ? "—" : reading(metric, value)}
          />
        ))}
      </div>
    </section>
  );
}
