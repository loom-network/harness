import { lazy, Suspense } from "react";
import { Link, Outlet, createRootRoute, useRouterState } from "@tanstack/react-router";
import { useMutation, useQuery } from "@tanstack/react-query";
import { ApiError, api } from "@/api";
import { Brand } from "@/components/brand";
import { Loading, Trouble } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { changeViewer, sessionQuery } from "@/lib/queries";

const Pairing = lazy(async () => ({ default: (await import("@/components/pairing")).Pairing }));
const Shell = lazy(async () => ({ default: (await import("@/components/shell")).Shell }));

export const Route = createRootRoute({
  component: Root,
  notFoundComponent: () => (
    <main className="bounds py-10">
      <p className="mb-4">This page doesn’t exist.</p>
      <Link className="underline" to="/">
        Back to Harness
      </Link>
    </main>
  ),
});

function Root() {
  const publicView = useRouterState({
    select: (state) => state.matches.some((match) => match.routeId === "/status"),
  });
  return publicView ? <Outlet /> : <PrivateDashboard />;
}

function Denied() {
  const logout = useMutation({ mutationFn: api.logout, onSuccess: () => changeViewer(null) });
  return (
    <div>
      <Button
        type="button"
        variant="outline"
        onClick={() => logout.mutate()}
        disabled={logout.isPending}
      >
        Sign out of this browser
      </Button>
      {logout.error && (
        <p role="alert" className="text-destructive">
          {logout.error.message}
        </p>
      )}
    </div>
  );
}

function PrivateDashboard() {
  const session = useQuery(sessionQuery);
  // A return from public status must confirm the cookie before showing cached data or pairing.
  if (!session.isFetchedAfterMount || session.isPending || session.error) {
    return (
      <main className="mx-auto max-w-md space-y-12 px-5 pt-[20dvh]">
        <Brand />
        {session.error ? (
          <div className="space-y-4">
            <Trouble error={session.error} retry={session.refetch} />
            {session.error instanceof ApiError && session.error.status === 403 && <Denied />}
            <Link className="text-sm underline" to="/status">
              View network status
            </Link>
          </div>
        ) : (
          <Loading label="Checking dashboard access" />
        )}
      </main>
    );
  }
  return (
    <Suspense fallback={<Loading label="Opening Harness" />}>
      {session.data ? <Shell key={session.data.id} viewer={session.data} /> : <Pairing />}
    </Suspense>
  );
}
