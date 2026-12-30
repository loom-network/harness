import { MutationCache, QueryCache, QueryClient, queryOptions } from "@tanstack/react-query";
import { ApiError, api } from "@/api";
import type { Viewer } from "@/contract";

function recheckAccess(error: Error) {
  if (error instanceof ApiError && [401, 403].includes(error.status)) {
    // Only the session endpoint can confirm that the browser needs a new code.
    void queryClient.invalidateQueries({ queryKey: ["session"] }, { cancelRefetch: false });
  }
}

export const queryClient = new QueryClient({
  defaultOptions: { queries: { retry: false, staleTime: 2_000 } },
  mutationCache: new MutationCache({ onError: recheckAccess }),
  queryCache: new QueryCache({
    onError(error, query) {
      if (query.queryKey[0] === "network") recheckAccess(error);
    },
    onSuccess(data, query) {
      if (query.queryKey[0] !== "session") return;
      if (data) queryClient.removeQueries({ queryKey: ["pair"] });
      else queryClient.removeQueries({ queryKey: ["network"] });
    },
  }),
});

export function changeViewer(viewer: Viewer | null) {
  void queryClient.cancelQueries({ queryKey: ["session"] });
  queryClient.removeQueries({ queryKey: ["network"] });
  queryClient.removeQueries({ queryKey: ["pair"] });
  queryClient.setQueryData(["session"], viewer);
}

export const sessionQuery = queryOptions({
  queryKey: ["session"],
  queryFn: async () => {
    try {
      return await api.session();
    } catch (error) {
      if (error instanceof ApiError && error.status === 401) return null;
      throw error;
    }
  },
  refetchOnMount: "always",
  refetchInterval: ({ state }) => {
    if (state.error instanceof ApiError && state.error.status === 403) return 30_000;
    return state.error ? 5_000 : 30_000;
  },
});

export const previewQuery = queryOptions({
  queryKey: ["preview"],
  queryFn: () => api.preview(),
  refetchInterval: 3_000,
});

export const snapshotQuery = (viewer: Viewer) =>
  queryOptions({
    queryKey: ["network", viewer.id, viewer.manage, "snapshot"],
    gcTime: 0,
    queryFn: () => api.snapshot(),
    refetchInterval: 3_000,
  });
