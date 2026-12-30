import { createFileRoute } from "@tanstack/react-router";
import { useNetwork } from "@/components/network";
import { Overview } from "@/components/overview";

export const Route = createFileRoute("/")({ component: OverviewPage });

function OverviewPage() {
  const { data, refresh } = useNetwork();
  return <Overview data={data} refresh={refresh} />;
}
