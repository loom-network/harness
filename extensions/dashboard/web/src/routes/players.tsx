import { createFileRoute } from "@tanstack/react-router";
import type { ColumnDef } from "@tanstack/react-table";
import { api } from "@/api";
import { useNetwork } from "@/components/network";
import { Inspector } from "@/components/players/inspector";
import { Report, useReport } from "@/components/report";
import { Roster } from "@/components/roster";
import { PageHeading } from "@/components/section";
import { formatDate } from "@/lib/format";
import type { KnownPlayer } from "@/lib/operations";

export const Route = createFileRoute("/players")({ component: Players });

const columns: ColumnDef<KnownPlayer>[] = [
  {
    id: "player",
    accessorFn: (player) => player.name + " " + player.id,
    header: "Player",
    cell: ({ row }) => <span className="font-sans font-semibold">{row.original.name}</span>,
  },
  {
    id: "status",
    header: "Status",
    accessorFn: (player) => (player.online ? "Online" : "Offline"),
    cell: ({ row, getValue }) => (
      <span className={row.original.online ? "text-live" : "text-muted-foreground"}>
        <span className="mr-2 inline-block size-2 rounded-full bg-current" aria-hidden />
        <span className="font-sans text-sm">{String(getValue())}</span>
      </span>
    ),
  },
  {
    accessorKey: "server",
    header: "Last server",
    cell: ({ row }) => row.original.server || "—",
  },
  {
    accessorKey: "region",
    header: "Region",
    cell: ({ row }) =>
      row.original.online && row.original.region >= 0 ? row.original.region : "—",
  },
  {
    accessorKey: "queue",
    header: "Queue",
    cell: ({ row }) => (row.original.online ? row.original.queue : "—"),
  },
  {
    accessorKey: "lastSeen",
    header: "Last seen",
    cell: ({ row: { original } }) =>
      original.online ? "Now" : original.lastSeen ? formatDate(original.lastSeen) : "Unknown",
  },
];

function Players() {
  const { data, refresh } = useNetwork();
  const players = useReport(["players"], api.players, 5_000);
  return (
    <>
      <PageHeading title="Players" time={players.dataUpdatedAt || data.time} refresh={refresh} />
      <Report result={players} label="Reading player directory">
        {(directory) => (
          <Roster
            name="players"
            data={directory}
            columns={columns}
            identify={(player) => player.id}
            details={(player) => <Inspector player={player} />}
            empty="Players will appear here after their first connection."
          />
        )}
      </Report>
    </>
  );
}
