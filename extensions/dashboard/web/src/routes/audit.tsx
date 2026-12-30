import { createFileRoute, Link } from "@tanstack/react-router";
import type { ColumnDef } from "@tanstack/react-table";
import { z } from "zod";
import { api } from "@/api";
import { Sessions } from "@/components/audit/sessions";
import { useNetwork } from "@/components/network";
import { Empty, Report, useReport } from "@/components/report";
import { Roster } from "@/components/roster";
import { PageHeading } from "@/components/section";
import { formatDate, formatTime } from "@/lib/format";
import type { Audit } from "@/lib/operations";

export const Route = createFileRoute("/audit")({
  validateSearch: z.object({ view: z.literal("sessions").optional() }),
  component: AuditLog,
});

const columns: ColumnDef<Audit>[] = [
  {
    accessorKey: "time",
    header: "Time",
    cell: ({ row }) => (
      <time title={formatTime(row.original.time)}>{formatDate(row.original.time)}</time>
    ),
  },
  {
    accessorKey: "actor",
    header: "Operator",
    cell: ({ row }) => (
      <strong className="font-sans text-sm font-medium">{row.original.actor}</strong>
    ),
  },
  { accessorKey: "action", header: "Action" },
  {
    accessorKey: "target",
    header: "Target",
    cell: ({ row }) => (
      <span className="inline-block max-w-xs break-all whitespace-normal">
        {row.original.target || "—"}
      </span>
    ),
  },
  { accessorKey: "permission", header: "Permission" },
  {
    id: "result",
    header: "Result",
    accessorFn: (item) => (item.success ? "Succeeded" : "Failed"),
    cell: ({ row, getValue }) => (
      <span className={row.original.success ? "text-live" : "text-destructive"}>
        {String(getValue())}
      </span>
    ),
  },
];

function Activity() {
  const events = useReport(["audit"], api.audit);
  return (
    <Report result={events} label="Reading operator activity">
      {(list) => (
        <Roster
          name="events"
          columns={columns}
          data={list}
          identify={(event, index) => event.time + "-" + index}
          empty="No operator actions recorded."
        />
      )}
    </Report>
  );
}

function AuditLog() {
  const { viewer, data, refresh } = useNetwork();
  const { view } = Route.useSearch();
  return (
    <>
      <PageHeading title="Audit log" time={data.time} refresh={refresh} />
      {viewer.manage ? (
        <>
          <nav aria-label="Operator audit" className="mb-6 flex gap-7 border-b">
            <Link to="/audit" search={{}} activeOptions={{ exact: true }} className="app-tab">
              Operator activity
            </Link>
            <Link to="/audit" search={{ view: "sessions" }} className="app-tab">
              Browser sessions
            </Link>
          </nav>
          {view === "sessions" ? <Sessions /> : <Activity />}
        </>
      ) : (
        <Empty>Manager access is required to view the audit log and browser sessions.</Empty>
      )}
    </>
  );
}
