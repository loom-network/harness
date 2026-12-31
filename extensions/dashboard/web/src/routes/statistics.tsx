import { createFileRoute, Link } from "@tanstack/react-router";
import type { ColumnDef } from "@tanstack/react-table";
import { z } from "zod";
import { api } from "@/api";
import { Empty, Report, useReport } from "@/components/report";
import { Roster } from "@/components/roster";
import { PageHeading } from "@/components/section";
import { SignalChart } from "@/components/signal-chart";
import { Button } from "@/components/ui/button";
import { number } from "@/lib/format";
import { percentile, statisticsRange, type Statistics } from "@/lib/statistics";

export const Route = createFileRoute("/statistics")({
  validateSearch: z.object({ range: statisticsRange.optional().catch(undefined) }),
  component: StatisticsPage,
});

const backends: ColumnDef<Statistics["servers"][number]>[] = [
  { accessorKey: "id", header: "Server" },
  { accessorKey: "peak", header: "Peak players" },
  { accessorKey: "tps", header: "Mean TPS", cell: ({ row }) => row.original.tps.toFixed(1) },
  { accessorKey: "mspt", header: "Mean tick time", cell: ({ row }) => `${row.original.mspt.toFixed(1)} ms` },
  { accessorKey: "p95", header: "Highest sampled p95", cell: ({ row }) => `${row.original.p95.toFixed(1)} ms` },
];

const failures: ColumnDef<Statistics["failures"][number]>[] = [
  { accessorKey: "server", header: "Backend", cell: ({ row }) => row.original.server || "Unassigned" },
  { accessorKey: "protocol", header: "Client protocol", cell: ({ row }) => row.original.protocol || "Other" },
  { accessorKey: "count", header: "Failed attempts" },
];

function ReportBody({ data }: { data: Statistics }) {
  if (!data.totals) return <Empty>Statistics will appear after the first sample is saved.</Empty>;
  const { login, transfer, queue, addonTimeouts } = data.totals;
  const chart = {
    time: data.time,
    servers: data.servers.map((server) => ({ ...server, players: server.peak, ready: false })),
    history: data.points.flatMap((point) => point.servers.map((server) => ({
      time: point.time, server: server.id, tps: server.tps, mspt: server.mspt, players: server.peak,
    }))),
  };
  const counters = [
    ["Peak players", number(data.peak ?? 0), "Sampled every five seconds"],
    ...([["Joins", login], ["Transfers", transfer]] as const).map(([label, volume]) => {
      const total = volume.success + volume.failure;
      const success = total ? `${(volume.success / total * 100).toFixed(1)}% succeeded` : "No attempts";
      return [label, number(total), `${success} · p50 ${percentile(volume.buckets, data.boundsMs, .5)} · p95 ${percentile(volume.buckets, data.boundsMs, .95)}`];
    }),
    ["Queue wait p95", percentile(queue, data.boundsMs, .95), `${number(queue.at(-1) ?? 0)} completed local waits`],
    ["Addon timeouts", number(addonTimeouts), "Across loaded addons"],
  ];
  return (
    <div className="space-y-6">
      <dl className="grid gap-3 sm:grid-cols-2 xl:grid-cols-5">
        {counters.map(([label, value, detail]) => (
          <div className="rounded-lg border bg-card p-4" key={label}>
            <dt className="text-sm text-muted-foreground">{label}</dt>
            <dd className="my-2 font-mono text-2xl">{value}</dd>
            <dd className="text-xs text-muted-foreground">{detail}</dd>
          </div>
        ))}
      </dl>
      <SignalChart key={data.range} data={chart} window={data.range === "1h" ? 60 : 1440} cadence={data.step} />
      <Roster name="backend performance" data={data.servers} columns={backends} identify={(row) => row.id} empty="No ready backend samples in this period." />
      <Roster name="routing failures" data={data.failures} columns={failures} identify={(row) => JSON.stringify([row.protocol, row.server])} empty="No routing failures in this period." />
    </div>
  );
}

function StatisticsPage() {
  const { range = "1h" } = Route.useSearch();
  const report = useReport(["statistics", range], () => api.statistics(range), 15_000);
  return (
    <>
      <PageHeading title="Proxy statistics" time={report.dataUpdatedAt} refresh={report.refetch} />
      <div className="mb-5 flex gap-2" aria-label="Statistics period">
        <Button variant={range === "1h" ? "secondary" : "ghost"} asChild>
          <Link to="/statistics" search={{ range: "1h" }}>Last hour</Link>
        </Button>
        <Button variant={range === "24h" ? "secondary" : "ghost"} asChild>
          <Link to="/statistics" search={{ range: "24h" }}>Last 24 hours</Link>
        </Button>
      </div>
      <Report result={report} label="Reading stored statistics">{(data) => <ReportBody data={data} />}</Report>
    </>
  );
}
