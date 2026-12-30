import { createFileRoute, Link } from "@tanstack/react-router";
import { z } from "zod";
import { api } from "@/api";
import { useNetwork } from "@/components/network";
import { Explorer } from "@/components/regions/explorer";
import { Empty, Report, useReport } from "@/components/report";
import { PageHeading } from "@/components/section";

export const Route = createFileRoute("/regions")({
  validateSearch: z.object({ server: z.string().optional() }),
  component: Regions,
});

function Regions() {
  const { data, refresh } = useNetwork();
  const { server } = Route.useSearch();
  const selected =
    data.servers.find(({ id }) => id === server) ||
    data.servers.find(({ ready }) => ready) ||
    data.servers[0];
  if (!selected) {
    return (
      <>
        <PageHeading title="Regions" time={data.time} refresh={refresh} />
        <Empty>Add a Loom server to start exploring regions.</Empty>
      </>
    );
  }
  return <RegionView key={selected.id} server={selected.id} />;
}

function RegionView({ server }: { server: string }) {
  const { data, refresh } = useNetwork();
  const result = useReport(["regions", server], () => api.regions(server), 3_000);
  return (
    <>
      <PageHeading title="Regions" time={result.data?.time || data.time} refresh={refresh} />
      <nav aria-label="Loom servers" className="mb-5 flex gap-7 overflow-x-auto border-b">
        {data.servers.map(({ id }) => (
          <Link
            to="/regions"
            key={id}
            search={{ server: id }}
            className="app-tab font-mono"
            aria-current={server === id ? "page" : undefined}
          >
            {id}
          </Link>
        ))}
      </nav>
      <Report result={result} label={"Reading regions on " + server}>
        {({ regions }) => <Explorer regions={regions} />}
      </Report>
    </>
  );
}
