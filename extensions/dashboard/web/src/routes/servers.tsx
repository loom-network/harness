import { createFileRoute } from "@tanstack/react-router";
import { useNetwork } from "@/components/network";
import { PageHeading } from "@/components/section";
import { ServerList } from "@/components/server-list";

export const Route = createFileRoute("/servers")({ component: Servers });

function Servers() {
  const { data, refresh } = useNetwork();
  return (
    <>
      <PageHeading title="Servers" time={data.time} refresh={refresh} />
      <ServerList servers={data.servers} />
    </>
  );
}
