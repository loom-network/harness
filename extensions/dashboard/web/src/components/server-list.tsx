import type { ColumnDef } from "@tanstack/react-table";
import { Link } from "@tanstack/react-router";
import { Map } from "lucide-react";
import type { Server } from "@/contract";
import { number } from "@/lib/format";
import { Control } from "./control";
import { Roster } from "./roster";
import { Maintenance, mayRestart } from "./servers/maintenance";
import { Button } from "./ui/button";

export function serverState(server: Server) {
  if (mayRestart(server)) return "Drained";
  if (server.draining) return "Draining";
  if (!server.ready) return "Unavailable";
  if (server.overloaded > 0) return "Overloaded";
  return "Ready";
}

function Status({ server }: { server: Server }) {
  const state = serverState(server);
  const color =
    state === "Unavailable" ? "text-destructive" : state === "Ready" ? "text-live" : "text-warning";
  return (
    <span className={"inline-flex items-center gap-2 font-sans text-sm " + color}>
      <span className="size-2 rounded-full bg-current" aria-hidden />
      {state}
    </span>
  );
}

const columns: ColumnDef<Server>[] = [
  {
    accessorKey: "id",
    header: "Server",
    cell: ({ row }) => <strong className="font-medium">{row.original.id}</strong>,
  },
  {
    id: "status",
    header: "Status",
    accessorFn: serverState,
    cell: ({ row }) => <Status server={row.original} />,
  },
  {
    accessorKey: "players",
    header: "Players",
    cell: ({ row: { original: server } }) => (
      <>
        {number(server.players)}
        <span className="text-muted-foreground"> / {number(server.capacity)}</span>
      </>
    ),
  },
  {
    accessorKey: "tps",
    header: "TPS",
    cell: ({ row }) => (row.original.ready ? row.original.tps.toFixed(1) : "—"),
  },
  {
    accessorKey: "mspt",
    header: "Tick time",
    cell: ({ row }) => (row.original.ready ? row.original.mspt.toFixed(2) + " ms" : "—"),
  },
  {
    accessorKey: "p95",
    header: "P95",
    cell: ({ row }) => (row.original.ready ? row.original.p95.toFixed(2) + " ms" : "—"),
  },
  { accessorKey: "workers", header: "Workers" },
];

function ServerDetails({ server }: { server: Server }) {
  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-6">
        <dl className="flex flex-wrap gap-x-10 gap-y-4">
          {[
            ["Reserved slots", server.reserved],
            ["Queue", server.queue],
            ["Overloaded regions", server.overloaded],
          ].map(([key, value]) => (
            <div key={key}>
              <dt className="text-muted-foreground">{key}</dt>
              <dd className="mt-1 font-mono">{value}</dd>
            </div>
          ))}
        </dl>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" asChild>
            <Link to="/regions" search={{ server: server.id }}>
              <Map aria-hidden /> Explore regions
            </Link>
          </Button>
          <Control server={server} />
        </div>
      </div>
      <Maintenance server={server} />
    </>
  );
}

export function ServerList({ servers, compact = false }: { servers: Server[]; compact?: boolean }) {
  return (
    <Roster
      name="servers"
      data={servers}
      columns={columns}
      identify={(server) => server.id}
      details={compact ? undefined : (server) => <ServerDetails server={server} />}
      compact={compact}
      empty="No servers are reporting yet."
    />
  );
}
