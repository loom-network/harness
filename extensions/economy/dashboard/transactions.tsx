import { useId, useState } from "react";
import type { ColumnDef } from "@tanstack/react-table";
import { z } from "zod";
import type { AddonPageProps } from "@/components/addons/react-page";
import { Empty } from "@/components/report";
import { Roster } from "@/components/roster";
import { number } from "@/lib/format";

const ledger = z.object({
  transactions: z.array(z.object({
    id: z.string(), time: z.number().int().nonnegative(), action: z.string(),
    sender: z.string(), recipient: z.string(), amount: z.number().int(),
  })).max(100),
});
type Transaction = z.infer<typeof ledger>["transactions"][number];

const utc = new Intl.DateTimeFormat(undefined, {
  year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", timeZone: "UTC",
});

const columns: ColumnDef<Transaction>[] = [
  { accessorKey: "time", header: "Date (UTC)", cell: ({ row }) => utc.format(row.original.time) },
  { accessorKey: "action", header: "Action", cell: ({ row }) => actionLabel(row.original.action) },
  { accessorKey: "sender", header: "From" },
  { accessorKey: "recipient", header: "To" },
  { accessorKey: "amount", header: "Coins", cell: ({ row }) => number(row.original.amount) },
];

function actionLabel(action: string) {
  return action.replaceAll("_", " ").replace(/^./, (letter) => letter.toUpperCase());
}

export default function Transactions({ data }: AddonPageProps) {
  const id = useId();
  const [action, setAction] = useState("");
  const result = ledger.safeParse(data);
  if (!result.success) return <Empty>The Economy addon returned an invalid transaction payload.</Empty>;
  const { transactions } = result.data;
  const actions = [...new Set(transactions.map((entry) => entry.action))].sort();
  const entries = action ? transactions.filter((entry) => entry.action === action) : transactions;
  const largest = Math.max(0, ...entries.map(({ amount }) => Math.abs(amount)));
  return (
    <div className="space-y-5">
      <dl className="grid gap-3 sm:grid-cols-2">
        <div className="rounded-lg border bg-card p-4">
          <dt className="text-sm text-muted-foreground">Transactions shown</dt>
          <dd className="mt-1 font-mono text-2xl">{number(entries.length)}</dd>
        </div>
        <div className="rounded-lg border bg-card p-4">
          <dt className="text-sm text-muted-foreground">Largest transaction</dt>
          <dd className="mt-1 font-mono text-2xl">{number(largest)} coins</dd>
        </div>
      </dl>
      {actions.length > 0 && (
        <div className="grid w-fit gap-1.5">
          <label htmlFor={id}>Transaction action</label>
          <select
            id={id}
            className="h-10 rounded-md border border-input bg-card px-2 focus-visible:outline-2"
            value={action}
            onChange={(event) => setAction(event.target.value)}
          >
            <option value="">All actions</option>
            {actions.map((value) => <option key={value} value={value}>{actionLabel(value)}</option>)}
          </select>
        </div>
      )}
      <Roster name="transactions" data={entries} columns={columns} identify={(entry) => entry.id}
        empty="No transactions recorded." />
    </div>
  );
}
