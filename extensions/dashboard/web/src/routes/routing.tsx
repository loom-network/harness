import { useId, useState } from "react";
import { createFileRoute, Link } from "@tanstack/react-router";
import type { ColumnDef } from "@tanstack/react-table";
import { z } from "zod";
import { api } from "@/api";
import { CopyButton } from "@/components/copy-button";
import { Empty, Report, useReport } from "@/components/report";
import { Roster } from "@/components/roster";
import { PageHeading } from "@/components/section";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import type { RoutingTrace, TraceSummary } from "@/contract";
import { elapsed, formatDate } from "@/lib/format";

export const Route = createFileRoute("/routing")({
  validateSearch: z.object({ trace: z.uuid().optional().catch(undefined) }),
  component: Routing,
});

const columns: ColumnDef<TraceSummary>[] = [
  { accessorKey: "kind", header: "Attempt" },
  { accessorKey: "destination", header: "Destination", cell: ({ row }) => row.original.destination || "—" },
  { accessorKey: "protocol", header: "Protocol", cell: ({ row }) => row.original.protocol ?? "—" },
  { id: "result", header: "Result", accessorFn: (trace) => trace.success ? "Succeeded" : "Failed" },
  { accessorKey: "time", header: "Time", cell: ({ row }) => formatDate(row.original.time) },
  {
    accessorKey: "traceId", header: "Reference",
    cell: ({ row }) => <Link className="underline" to="/routing" search={{ trace: row.original.traceId }}>
      {row.original.traceId.slice(0, 8)}
    </Link>,
  },
];

const labels: Record<string, string> = {
  no_fresh_health: "Health unavailable",
  no_spawn: "No spawn capacity",
  full: "At capacity",
  state_profile_mismatch: "Player state mismatch",
};

function decision(code: string) {
  return labels[code] ?? code.replaceAll("_", " ").replace(/^./, (letter) => letter.toUpperCase());
}

function TraceDetails({ trace }: { trace: RoutingTrace }) {
  return (
    <section className="rounded-lg border bg-card p-5" aria-label="Routing trace">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="section-title capitalize">{trace.kind} · {trace.success ? "Succeeded" : "Failed"}</h2>
        <span className="flex items-center gap-2 break-all font-mono text-xs">
          {trace.traceId} <CopyButton label="Copy trace ID" text={trace.traceId} compact />
        </span>
      </div>
      <p className="my-3 text-muted-foreground">
        {formatDate(trace.time)} · {elapsed(trace.elapsedMs * 1000)} · Config revision {trace.revision}
        {trace.protocol && ` · Protocol ${trace.protocol}`}
      </p>
      <p className="break-words">
        {trace.source && `${trace.source} → `}
        {trace.destination || trace.requested || "No destination"}
      </p>
      {trace.reason && <p className="mt-2 break-words">{trace.reason}</p>}
      {trace.routes.length > 1 && <p className="mt-2 break-words">Routes tried: {trace.routes.join(" → ")}</p>}
      {trace.recoveredFrom && (
        <Link className="mt-2 inline-block underline" to="/routing" search={{ trace: trace.recoveredFrom }}>
          Open original handoff trace
        </Link>
      )}
      <div className="mt-5 grid gap-5 border-t pt-4 md:grid-cols-2">
        <section>
          <h3 className="font-semibold">Candidate servers</h3>
          {trace.candidates.length === 0 && <p className="mt-2 text-muted-foreground">No candidates evaluated.</p>}
          <ul className="mt-2 max-h-72 divide-y overflow-auto">
            {trace.candidates.map((candidate, index) => (
              <li key={index} className="flex flex-wrap justify-between gap-2 py-2">
                <strong>{candidate.server}</strong>
                <span>{decision(candidate.eligibility)} · Tier {candidate.tier + 1}</span>
              </li>
            ))}
          </ul>
        </section>
        <section>
          <h3 className="font-semibold">Timing</h3>
          <ol className="mt-2 max-h-72 divide-y overflow-auto">
            {trace.stages.map((stage, index) => (
              <li key={index} className="flex justify-between gap-2 py-2 capitalize">
                {stage.name} <span className="font-mono text-sm">{elapsed(stage.ms * 1000)}</span>
              </li>
            ))}
          </ol>
        </section>
      </div>
      {trace.attempts.length > 0 && (
        <section className="mt-4 border-t pt-4">
          <h3 className="font-semibold">Admission attempts</h3>
          <ul className="mt-2 max-h-48 divide-y overflow-auto">
            {trace.attempts.map((attempt, index) => (
              <li key={index} className="flex flex-wrap justify-between gap-2 py-2">
                {attempt.server} · {attempt.stage} <span>{decision(attempt.outcome)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
      {trace.omittedEvents > 0 && <p className="mt-3 text-muted-foreground">{trace.omittedEvents} additional events omitted.</p>}
    </section>
  );
}

function SelectedTrace({ id }: { id: string }) {
  const query = useReport(["trace", id], () => api.trace(id), 30_000);
  return <Report result={query} label="Reading routing trace">{(trace) => <TraceDetails trace={trace} />}</Report>;
}

function Routing() {
  const { trace } = Route.useSearch();
  const navigate = Route.useNavigate();
  const id = useId();
  const [input, setInput] = useState(trace ?? "");
  const [invalid, setInvalid] = useState(false);
  const recent = useReport(["routing"], api.routing, 5_000);
  const open = (id?: string) => void navigate({ search: { trace: id } });
  return (
    <>
      <PageHeading title="Routing diagnostics" time={recent.dataUpdatedAt} refresh={recent.refetch} />
      <form className="mb-5 flex flex-wrap items-end gap-3" onSubmit={(event) => {
        event.preventDefault();
        const result = z.uuid().safeParse(input.trim());
        setInvalid(!result.success);
        if (result.success) open(result.data);
      }}>
        <div className="grid w-full max-w-sm gap-1.5">
          <label htmlFor={id}>Routing reference</label>
          <Input id={id} className="font-mono" value={input} onChange={(event) => setInput(event.target.value)} aria-invalid={invalid} />
        </div>
        <Button type="submit">Open trace</Button>
        {trace && <Button type="button" variant="ghost" onClick={() => open()}>Show recent traces</Button>}
        {invalid && <p className="w-full text-destructive" role="alert">Enter a valid routing reference.</p>}
      </form>
      {trace ? <SelectedTrace id={trace} /> : (
        <Report result={recent} label="Reading recent routing attempts">
          {(items) => items.length ? (
            <Roster name="routing attempts" data={items} columns={columns} identify={(item) => item.traceId} empty="No matching attempts." />
          ) : <Empty>No routing attempts recorded yet.</Empty>}
        </Report>
      )}
    </>
  );
}
