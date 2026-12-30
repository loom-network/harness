import type { ColumnDef } from "@tanstack/react-table";
import { api } from "@/api";
import { useNetwork } from "@/components/network";
import { Report, useReport } from "@/components/report";
import { Roster } from "@/components/roster";
import type { Addon } from "@/contract";
import { elapsed, number } from "@/lib/format";
import type { Manifest } from "@/lib/operations";
import { Editor } from "./settings";

type Entry = { name: string; manifest?: Manifest; stats?: Addon };

const columns: ColumnDef<Entry>[] = [
  {
    accessorKey: "name",
    header: "Addon",
    cell: ({ row }) => <strong className="font-medium">{row.original.name}</strong>,
  },
  { accessorFn: ({ manifest }) => manifest?.commands.length, header: "Commands" },
  {
    accessorFn: ({ stats }) => stats?.calls,
    header: "Calls",
    cell: ({ row }) => (row.original.stats ? number(row.original.stats.calls) : "—"),
  },
  {
    accessorFn: ({ stats }) => stats?.failed,
    header: "Failures",
    cell: ({
      row: {
        original: { stats },
      },
    }) => (
      <span className={stats?.failed ? "text-destructive font-medium" : ""}>
        {stats ? number(stats.failed) : "—"}
      </span>
    ),
  },
  {
    accessorFn: ({ stats }) => stats?.avgUs,
    header: "Mean duration",
    cell: ({
      row: {
        original: { stats },
      },
    }) => (stats?.calls ? elapsed(stats.avgUs) : "—"),
  },
  {
    accessorFn: ({ stats }) => stats?.maxUs,
    header: "Slowest call",
    cell: ({
      row: {
        original: { stats },
      },
    }) => (stats?.calls ? elapsed(stats.maxUs) : "—"),
  },
];

function ManifestDetails({ manifest }: { manifest?: Manifest }) {
  const { viewer } = useNetwork();
  if (!manifest) return <p className="text-muted-foreground">Addon metadata is unavailable.</p>;
  const groups = [
    ["Commands", manifest.commands.map((name) => (name.startsWith("/") ? name : "/" + name))],
    ["Permissions", manifest.permissions],
    ["Dependencies", manifest.dependencies],
    ["Requires", manifest.requires],
    ["Provides", manifest.provides],
  ] as const;
  return (
    <section>
      <h2 className="section-title mb-4 border-b pb-3 break-all">{manifest.name}</h2>
      <div className="grid gap-6 md:grid-cols-[1.3fr_1fr] md:gap-10">
        <dl className="min-w-0 space-y-4">
          {groups.map(([label, values]) => (
            <div key={label} className="grid gap-1 sm:grid-cols-[7rem_1fr]">
              <dt className="font-medium">{label}</dt>
              <dd className="max-h-40 overflow-y-auto break-all font-mono text-xs leading-5">
                {values.length ? (
                  values.join(", ")
                ) : (
                  <span className="text-muted-foreground">None</span>
                )}
              </dd>
            </div>
          ))}
        </dl>
        {viewer.manage && <Editor addon={manifest} />}
      </div>
    </section>
  );
}

export function Catalog() {
  const { data } = useNetwork();
  const manifests = useReport(["addons"], api.addons);
  return (
    <Report result={manifests} label="Reading installed addons">
      {(list) => {
        const available = new Map(list.map((manifest) => [manifest.name, manifest]));
        const metrics = new Map(data.addons.map((stats) => [stats.name, stats]));
        const names = new Set([...available.keys(), ...metrics.keys()]);
        return (
          <Roster
            name="addons"
            columns={columns}
            identify={({ name }) => name}
            data={[...names].map((name) => ({
              name,
              manifest: available.get(name),
              stats: metrics.get(name),
            }))}
            details={({ manifest }) => <ManifestDetails manifest={manifest} />}
            empty="No addons have loaded."
          />
        );
      }}
    </Report>
  );
}
