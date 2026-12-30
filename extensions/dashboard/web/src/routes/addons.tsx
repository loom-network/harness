import { Link, createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { api } from "@/api";
import { Catalog } from "@/components/addons/catalog";
import { AddonPage } from "@/components/addons/page";
import { Trouble } from "@/components/feedback";
import { useNetwork } from "@/components/network";
import { Empty, useReport } from "@/components/report";
import { PageHeading } from "@/components/section";

export const Route = createFileRoute("/addons")({
  validateSearch: z.object({ addon: z.string().optional(), page: z.string().optional() }),
  component: Addons,
});

function Addons() {
  const { data, refresh } = useNetwork();
  const { addon, page } = Route.useSearch();
  const result = useReport(["pages"], api.pages);
  const pages = result.error ? [] : result.data || [];
  const active = pages.find((item) => item.addon === addon && item.id === page);
  return (
    <>
      <PageHeading title="Addons" time={data.time} refresh={refresh} />
      {(pages.length > 0 || addon) && (
        <nav aria-label="Addon pages" className="mb-6 flex gap-7 overflow-x-auto border-b">
          <Link to="/addons" search={{}} activeOptions={{ exact: true }} className="app-tab">
            Installed
          </Link>
          {pages.map((link) => (
            <Link
              key={link.addon + "/" + link.id}
              to="/addons"
              className="app-tab"
              search={{ addon: link.addon, page: link.id }}
            >
              {link.title}
              {pages.some((other) => other !== link && other.title === link.title) && (
                <span className="font-mono text-xs">{link.addon}</span>
              )}
            </Link>
          ))}
        </nav>
      )}
      {result.error && (
        <div className="mb-4">
          <Trouble error={result.error} retry={result.refetch} />
        </div>
      )}
      {!addon ? (
        <Catalog />
      ) : active ? (
        <AddonPage key={active.addon + "/" + active.id} link={active} />
      ) : (
        result.isSuccess && <Empty>This addon page is no longer available.</Empty>
      )}
    </>
  );
}
