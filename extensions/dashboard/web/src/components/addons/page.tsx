import type { ColumnDef } from "@tanstack/react-table";
import { api } from "@/api";
import { Empty, Report, useReport } from "@/components/report";
import { Roster } from "@/components/roster";
import type { PageLink, TablePage } from "@/lib/operations";
import { ReactPage } from "./react-page";

type Row = TablePage["rows"][number];

function PageTable({ page }: { page: TablePage }) {
  const columns: ColumnDef<Row>[] = page.columns.map((header, index) => ({
    id: "field-" + index,
    header,
    accessorFn: (row) => row[index],
    cell: ({ row }) => {
      const value = row.original[index];
      if (value == null) return "—";
      if (typeof value === "boolean") return value ? "Yes" : "No";
      return (
        <span className="inline-block max-w-sm break-words whitespace-pre-wrap">
          {String(value)}
        </span>
      );
    },
  }));
  if (!columns.length) return <Empty>No fields published for this page.</Empty>;
  return (
    <Roster
      name="rows"
      data={page.rows}
      columns={columns}
      identify={(_, index) => String(index)}
      empty="No records yet."
    />
  );
}

export function AddonPage({ link }: { link: PageLink }) {
  const result = useReport(["page", link.kind ?? "table", link.addon, link.id], () => api.page(link));
  return (
    <Report result={result} label={"Reading " + link.title}>
      {(page) => (
        <section>
          <div className="mb-5 flex flex-wrap items-baseline gap-x-3">
            <h2 className="section-title break-all">{page.title}</h2>
            <span className="font-mono text-xs text-muted-foreground">{link.addon}</span>
          </div>
          {"kind" in page ? <ReactPage link={link} data={page.data} /> : <PageTable page={page} />}
        </section>
      )}
    </Report>
  );
}
