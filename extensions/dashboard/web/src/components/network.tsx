import { createContext, useContext, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import type { Snapshot, Viewer } from "@/contract";
import { queryClient, snapshotQuery } from "@/lib/queries";
import { Loading, Trouble } from "./feedback";

type Network = { viewer: Viewer; data: Snapshot; refresh: () => void };
const NetworkContext = createContext<Network | null>(null);

export function useNetwork(): Network {
  const context = useContext(NetworkContext);
  if (!context) throw new Error("Network is unavailable.");
  return context;
}

export function NetworkProvider({ viewer, children }: { viewer: Viewer; children: ReactNode }) {
  const snapshot = useQuery(snapshotQuery(viewer));
  function refresh() {
    void queryClient.invalidateQueries({ queryKey: ["network", viewer.id, viewer.manage] });
  }
  return (
    <>
      {snapshot.isPending && (
        <div className="pt-12">
          <Loading label="Reading network health" />
        </div>
      )}
      {snapshot.error && (
        <div className="pt-8">
          <Trouble error={snapshot.error} retry={snapshot.refetch} />
        </div>
      )}
      {!snapshot.error && snapshot.data && (
        <NetworkContext.Provider value={{ viewer, data: snapshot.data, refresh }}>
          {children}
        </NetworkContext.Provider>
      )}
    </>
  );
}
