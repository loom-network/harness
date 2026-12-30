import { useState } from "react";
import { useMutation } from "@tanstack/react-query";
import type { ColumnDef } from "@tanstack/react-table";
import { Monitor } from "lucide-react";
import { api } from "@/api";
import { Confirm } from "@/components/confirm";
import { useNetwork } from "@/components/network";
import { Report, useReport } from "@/components/report";
import { Roster } from "@/components/roster";
import { Button } from "@/components/ui/button";
import { formatDate } from "@/lib/format";
import type { Session } from "@/lib/operations";
import { changeViewer } from "@/lib/queries";

const columns: ColumnDef<Session>[] = [
  {
    accessorKey: "name",
    header: "Account",
    cell: ({ row: { original } }) => (
      <div className="flex items-center gap-2 font-sans text-sm">
        <Monitor size={16} className="text-muted-foreground" aria-hidden />
        <strong className="font-medium">{original.name}</strong>
        {original.current && <span className="text-live">This browser</span>}
      </div>
    ),
  },
  {
    accessorKey: "id",
    header: "Reference",
    cell: ({ row }) => row.original.id.slice(0, 8),
  },
  {
    accessorKey: "createdAt",
    header: "Approved",
    cell: ({ row }) => formatDate(row.original.createdAt),
  },
  {
    accessorKey: "expiresAt",
    header: "Expires",
    cell: ({ row }) => formatDate(row.original.expiresAt),
  },
  {
    id: "revoke",
    header: "Access",
    cell: ({ row }) => <Revoke session={row.original} />,
  },
];

function Revoke({ session }: { session: Session }) {
  const { refresh } = useNetwork();
  const [open, setOpen] = useState(false);
  const revoke = useMutation({
    mutationFn: api.revoke,
    onSuccess() {
      setOpen(false);
      if (session.current) changeViewer(null);
      else refresh();
    },
  });
  return (
    <>
      <Button
        type="button"
        size="sm"
        variant="outline"
        aria-label={"Revoke " + session.name + " session approved " + formatDate(session.createdAt)}
        className="font-sans"
        onClick={() => {
          revoke.reset();
          setOpen(true);
        }}
      >
        Revoke
      </Button>
      <Confirm
        open={open}
        onCancel={() => setOpen(false)}
        onConfirm={() => revoke.mutate(session.id)}
        pending={revoke.isPending}
        error={revoke.error}
        title="Revoke this browser session?"
        action="Revoke session"
      >
        {session.current ? (
          "You’ll be signed out here. Run the in-game approval command to sign in again."
        ) : (
          <>
            Sign out <strong>{session.name}</strong> on the browser approved{" "}
            {formatDate(session.createdAt)}. Their other sessions will stay active.
          </>
        )}
      </Confirm>
    </>
  );
}

export function Sessions() {
  const sessions = useReport(["sessions"], api.sessions);
  return (
    <Report result={sessions} label="Reading browser sessions">
      {(list) => (
        <Roster
          name="sessions"
          data={list}
          columns={columns}
          identify={(session) => session.id}
          empty="No active browser sessions."
        />
      )}
    </Report>
  );
}
