import { useId, useState } from "react";
import { Crosshair } from "lucide-react";
import type { ColumnDef } from "@tanstack/react-table";
import { Button } from "@/components/ui/button";
import { Roster } from "@/components/roster";
import { Empty } from "@/components/report";
import { number } from "@/lib/format";
import type { Chunk, Region } from "@/lib/operations";
import { color, measures, reading, RegionMap, type Measure } from "./map";

const columns: ColumnDef<Chunk>[] = [
  { accessorKey: "x", header: "Chunk X" },
  { accessorKey: "z", header: "Chunk Z" },
  { accessorKey: "entities", header: "Entities" },
  { accessorKey: "players", header: "Players" },
];

function Entities({ chunk }: { chunk: Chunk }) {
  const types = Object.entries(chunk.types).sort((a, b) => b[1] - a[1]);
  if (!types.length) return <p>No entity types reported for this chunk.</p>;
  return (
    <dl className="grid gap-2 font-mono text-xs sm:grid-cols-2 sm:gap-x-8">
      {types.map(([type, count]) => (
        <div key={type} className="flex justify-between gap-3">
          <dt className="break-all">{type}</dt>
          <dd>{number(count)}</dd>
        </div>
      ))}
    </dl>
  );
}

function Details({ region }: { region: Region }) {
  const chunks = [...region.chunks].sort(
    (a, b) => b.entities - a.entities || b.players - a.players,
  );
  return (
    <section className="mt-7 grid gap-6 lg:grid-cols-[1fr_1.8fr]">
      <div>
        <h2 className="section-title flex items-center gap-2 break-all">
          <Crosshair size={18} aria-hidden /> Region {region.id}
        </h2>
        <dl className="mt-4 divide-y text-sm">
          {[
            ["Tick time", reading(region, "mspt")],
            ["Worker time per tick", reading(region, "workerMs")],
            ["Workers in the last 5s", region.workers],
            ["Players", number(region.players)],
            ["Entities", number(region.entities)],
            ["Sampled chunks", number(chunks.length) + " / " + number(region.chunkCount)],
          ].map(([name, value]) => (
            <div key={name} className="flex justify-between py-2.5">
              <dt className="text-muted-foreground">{name}</dt>
              <dd className="font-mono">{value}</dd>
            </div>
          ))}
        </dl>
      </div>
      <div className="min-w-0">
        <h3 className="section-title mb-4">Chunk activity</h3>
        <Roster
          key={region.id}
          name="chunks"
          compact
          data={chunks}
          columns={columns}
          details={(chunk) => <Entities chunk={chunk} />}
          identify={({ x, z }) => x + "," + z}
          empty="No chunks reported in this sample."
        />
      </div>
    </section>
  );
}

export function Explorer({ regions }: { regions: Region[] }) {
  const id = useId();
  const [dimension, setDimension] = useState("");
  const [measure, setMeasure] = useState<Measure>("mspt");
  const [selected, setSelected] = useState<string>();
  const [focused, setFocused] = useState(false);
  if (!regions.length) return <Empty>This server hasn’t reported active regions yet.</Empty>;

  const dimensions = [...new Set(regions.map((region) => region.dimension))].sort();
  const current = dimensions.includes(dimension) ? dimension : dimensions[0];
  const ordered = regions
    .filter((region) => region.dimension === current)
    .sort((a, b) => b[measure] - a[measure] || a.id.localeCompare(b.id));
  const peak = measure === "mspt" ? 50 : ordered[0][measure];
  const active = ordered.find((region) => region.id === selected) || ordered[0];

  return (
    <>
      <section className="overflow-hidden rounded-lg border bg-card">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b p-4">
          <div className="flex max-w-full items-center gap-2">
            <label htmlFor={id} className="text-sm text-muted-foreground">
              Dimension
            </label>
            <select
              id={id}
              value={current}
              className="h-9 min-w-0 rounded border px-2 font-mono text-xs"
              onChange={(event) => {
                setDimension(event.target.value);
                setSelected(undefined);
                setFocused(false);
              }}
            >
              {dimensions.map((item) => (
                <option key={item}>{item}</option>
              ))}
            </select>
          </div>
          <div className="flex flex-wrap gap-1" role="group" aria-label="Map shading">
            {(Object.keys(measures) as Measure[]).map((key) => (
              <Button
                key={key}
                type="button"
                size="sm"
                aria-pressed={measure === key}
                variant={measure === key ? "secondary" : "ghost"}
                onClick={() => {
                  setMeasure(key);
                }}
              >
                {measures[key]}
              </Button>
            ))}
          </div>
        </div>
        <div className="grid lg:grid-cols-[minmax(0,2.15fr)_minmax(16rem,1fr)]">
          <RegionMap
            regions={focused ? [active] : ordered}
            selected={active}
            measure={measure}
            peak={peak}
            select={(region) => setSelected(region.id)}
          />
          <div className="flex min-w-0 flex-col border-t lg:border-t-0 lg:border-l">
            <div className="flex items-center justify-between gap-3 bg-muted/40 px-4 py-2">
              <h2 className="text-sm font-medium">Regions ({ordered.length})</h2>
              <Button
                type="button"
                size="sm"
                variant="outline"
                aria-pressed={focused}
                disabled={!active.chunks.length && !focused}
                onClick={() => setFocused(!focused)}
              >
                <Crosshair aria-hidden /> {focused ? "Show all" : "Focus"}
              </Button>
            </div>
            <ul className="max-h-52 divide-y overflow-y-auto lg:max-h-96">
              {ordered.map((region) => (
                <li key={region.id}>
                  <button
                    type="button"
                    aria-pressed={region === active}
                    className="flex w-full items-center gap-3 border-l-2 border-transparent px-4 py-3 text-left font-mono text-xs hover:bg-muted/50 focus-visible:outline-2 focus-visible:-outline-offset-2 aria-pressed:border-signal aria-pressed:bg-muted"
                    onClick={() => setSelected(region.id)}
                  >
                    <span
                      aria-hidden
                      className="size-3 shrink-0 rounded-xs"
                      style={{ backgroundColor: color(region, measure, peak) }}
                    />
                    <span className="break-all">{region.id}</span>
                    <span className="ml-auto shrink-0">{reading(region, measure)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        </div>
      </section>
      <Details region={active} />
    </>
  );
}
