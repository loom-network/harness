import { Link } from "@tanstack/react-router";
import { ArrowRight, Bell } from "lucide-react";
import { api } from "@/api";
import { useReport } from "@/components/report";

export function AlertSummary() {
  const incidents = useReport(["incidents"], api.incidents, 5_000);
  if (incidents.error) {
    return (
      <Link className="mb-4 flex items-center gap-2 text-sm text-warning" to="/incidents">
        <Bell size={16} aria-hidden /> Incident updates unavailable{" "}
        <ArrowRight size={16} aria-hidden />
      </Link>
    );
  }
  const active = incidents.data?.filter((item) => item.resolvedAt == null);
  if (!active?.length) return null;
  return (
    <Link
      to="/incidents"
      className="mb-4 flex items-center gap-3 rounded-lg border border-warning/30 bg-warning/5 px-4 py-3 text-sm hover:bg-warning/10"
    >
      <Bell size={16} aria-hidden className="text-warning" />
      <span role="status" className="shrink-0 font-semibold text-warning">
        {active.length} active {active.length === 1 ? "incident" : "incidents"}
      </span>
      <span className="truncate">{active[0].detail}</span>
      <ArrowRight className="ml-auto" size={16} aria-hidden />
    </Link>
  );
}
