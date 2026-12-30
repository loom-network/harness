import type { ReactNode } from "react";
import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import { Loading, Trouble } from "./feedback";
import { useNetwork } from "./network";

export function useReport<T>(key: string[], fetch: () => Promise<T>, interval = 10_000) {
  const { viewer } = useNetwork();
  return useQuery({
    queryKey: ["network", viewer.id, viewer.manage, ...key],
    queryFn: fetch,
    refetchInterval: interval,
    gcTime: 0,
  });
}

interface ReportProps<T> {
  result: UseQueryResult<T>;
  label: string;
  children: (value: T) => ReactNode;
}

export function Report<T>({ result, label, children }: ReportProps<T>) {
  if (result.error) return <Trouble error={result.error} retry={result.refetch} />;
  if (result.isPending) return <Loading label={label} />;
  return children(result.data);
}

export function Empty({ children }: { children: ReactNode }) {
  return (
    <p className="rounded-lg border bg-card px-5 py-10 text-center text-sm text-muted-foreground">
      {children}
    </p>
  );
}
