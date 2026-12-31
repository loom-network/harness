import { createFileRoute } from "@tanstack/react-router";
import { useNetwork } from "@/components/network";
import { PageHeading } from "@/components/section";
import { ServerList } from "@/components/server-list";
import { Listing } from "@/components/servers/listing";

export const Route = createFileRoute("/servers")({ component: Servers });

function Servers() {
  const { data, refresh, viewer } = useNetwork();
  return (
    <>
      <PageHeading title="Servers" time={data.time} refresh={refresh} />
      {viewer.manage && <Listing />}
      <ServerList servers={data.servers} />
    </>
  );
}
