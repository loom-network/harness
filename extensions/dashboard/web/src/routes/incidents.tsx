import { useState } from "react";
import { createFileRoute, Link } from "@tanstack/react-router";
import type { ColumnDef } from "@tanstack/react-table";
import { ArrowUpRight, CircleAlert, CircleCheck } from "lucide-react";
import { api } from "@/api";
import { useNetwork } from "@/components/network";
import { Report, useReport } from "@/components/report";
import { Roster } from "@/components/roster";
import { PageHeading } from "@/components/section";
import { Button } from "@/components/ui/button";
import { formatDate, formatTime } from "@/lib/format";
import type { Incident } from "@/lib/operations";

export const Route = createFileRoute("/incidents")({ component: Incidents });

const labels = { tps: "Low TPS", transfer: "Failed transfer", addon: "Addon timeout" };

const columns: ColumnDef<Incident>[] = [
  {
    id: "incident",
    header: "Incident",
    accessorFn: (item) => labels[item.kind] + " " + item.detail,
    cell: ({ row }) => (
      <strong className="font-sans font-medium">{labels[row.original.kind]}</strong>
    ),
  },
  {
    id: "state",
    header: "Status",
    accessorFn: (item) => (item.resolvedAt == null ? "Active" : "Resolved"),
    cell: ({ row, getValue }) => {
      const open = row.original.resolvedAt == null;
      const Icon = open ? CircleAlert : CircleCheck;
      return (
        <span
          className={
            "inline-flex items-center gap-2 font-sans text-sm " +
            (open ? "text-destructive" : "text-live")
          }
        >
          <Icon size={16} aria-hidden /> {String(getValue())}
        </span>
      );
    },
  },
  { accessorKey: "server", header: "Server", cell: ({ row }) => row.original.server || "—" },
  { accessorKey: "player", header: "Player", cell: ({ row }) => row.original.player || "—" },
  { accessorKey: "time", header: "Opened", cell: ({ row }) => formatDate(row.original.time) },
  {
    accessorKey: "resolvedAt",
    header: "Resolved",
    cell: ({ row }) =>
      row.original.resolvedAt == null ? "—" : formatDate(row.original.resolvedAt),
  },
];

function Details({ item }: { item: Incident }) {
  const { data } = useNetwork();
  const server = data.servers.find((entry) => entry.id === item.server);
  return (
    <section className="grid gap-5 md:grid-cols-[1fr_1.5fr]">
      <div className="space-y-3">
        <h2 className="section-title">{labels[item.kind]}</h2>
        <p className="break-words">{item.detail}</p>
        <dl className="flex flex-wrap gap-6">
          <div>
            <dt className="text-muted-foreground">Server</dt>
            <dd>{item.server || "Network"}</dd>
          </div>
          <div>
            <dt className="text-muted-foreground">Player</dt>
            <dd>{item.player || "Unspecified"}</dd>
          </div>
        </dl>
        {item.traceId && (
          <Link className="block w-fit hover:underline" to="/routing" search={{ trace: item.traceId }}>
            Open routing trace
          </Link>
        )}
        {server && (
          <Link
            className="inline-flex items-center gap-2 font-medium hover:underline"
            to="/regions"
            search={{ server: server.id }}
          >
            Explore regions <ArrowUpRight size={16} aria-hidden />
          </Link>
        )}
      </div>
      <div>
        <h3 className="mb-2 font-semibold">Timeline</h3>
        {!item.events.length && <p className="text-muted-foreground">No additional events.</p>}
        <ol className="max-h-60 divide-y overflow-auto">
          {item.events.map((event, index) => (
            <li
              key={event.time + "-" + index}
              className="flex flex-wrap items-baseline gap-x-4 gap-y-1 py-2"
            >
              <time
                className="font-mono text-xs text-muted-foreground"
                title={formatDate(event.time)}
              >
                {formatTime(event.time)}
              </time>
              <p className="min-w-0 flex-1 basis-40 break-words">{event.detail}</p>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}

function Incidents() {
  const { data, refresh } = useNetwork();
  const [open, setOpen] = useState(false);
  const result = useReport(["incidents"], api.incidents, 5_000);
  return (
    <>
      <PageHeading title="Incidents" time={result.dataUpdatedAt || data.time} refresh={refresh} />
      <Report result={result} label="Reading incident history">
        {(list) => {
          const active = list.filter((item) => item.resolvedAt == null);
          return (
            <>
              <div className="mb-5 flex gap-2" role="group" aria-label="Incident status">
                <Button
                  type="button"
                  variant={!open ? "secondary" : "ghost"}
                  aria-pressed={!open}
                  onClick={() => setOpen(false)}
                >
                  All history
                </Button>
                <Button
                  type="button"
                  variant={open ? "secondary" : "ghost"}
                  aria-pressed={open}
                  onClick={() => setOpen(true)}
                >
                  Active ({active.length})
                </Button>
              </div>
              <Roster
                name="incidents"
                data={open ? active : list}
                columns={columns}
                identify={(item) => item.id}
                details={(item) => <Details item={item} />}
                empty={open ? "No active incidents." : "No incidents recorded."}
              />
            </>
          );
        }}
      </Report>
    </>
  );
}
