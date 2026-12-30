import { Link, createFileRoute } from "@tanstack/react-router";
import { useQuery } from "@tanstack/react-query";
import { ArrowLeft, Eye } from "lucide-react";
import { Brand } from "@/components/brand";
import { Loading, Trouble } from "@/components/feedback";
import { Overview } from "@/components/overview";
import { previewQuery } from "@/lib/queries";

export const Route = createFileRoute("/status")({ component: Status });

function Status() {
  const result = useQuery(previewQuery);
  return (
    <>
      <header className="border-b bg-card">
        <div className="bounds flex min-h-16 items-center justify-between gap-3">
          <Brand />
          <span className="inline-flex items-center gap-2 text-sm text-muted-foreground">
            <Eye size={17} aria-hidden /> Public view
          </span>
        </div>
      </header>
      <main className="bounds pb-14">
        {result.error && (
          <div className="pt-8">
            <Trouble error={result.error} retry={result.refetch} />
          </div>
        )}
        {result.isPending && (
          <div className="pt-10">
            <Loading label="Checking server health" />
          </div>
        )}
        {result.data && <Overview data={result.data} refresh={result.refetch} preview />}
        <Link to="/" className="mt-8 inline-flex items-center gap-2 text-sm font-medium hover:text-primary">
          <ArrowLeft size={16} aria-hidden /> Back to Harness
        </Link>
      </main>
    </>
  );
}
