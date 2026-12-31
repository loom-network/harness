import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { RotateCw } from "lucide-react";
import { api } from "@/api";
import { Confirm } from "@/components/confirm";
import { useNetwork } from "@/components/network";
import { Button } from "@/components/ui/button";

type Status = Awaited<ReturnType<typeof api.maintenance>>;

function ready(status: Status) {
  return status.ready && status.draining && status.players === 0 && status.reserved === 0;
}

function instruction(status?: Status, failed = false) {
  if (failed) return "Could not verify current Loom status.";
  if (!status) return "Checking Loom status…";
  if (!ready(status)) return "Waiting for Loom to confirm the drain and clear all reservations.";
  if (!status.managed) return "Loom confirmed the drain. Restart this server from its console.";
  return "Loom confirmed the drain. Harness can restart it and wait for readiness.";
}

export function Restart({ server, drained }: { server: string; drained: boolean }) {
  const { refresh, viewer } = useNetwork();
  const [boot, setBoot] = useState<string>();
  const check = useQuery({
    queryKey: ["network", viewer.id, viewer.manage, "maintenance", server],
    queryFn: () => api.maintenance(server),
    enabled: drained,
    refetchInterval: drained ? 4000 : false,
  });
  const restart = useMutation({
    mutationFn: (boot: string) => api.restart({ type: "restart-managed", server, boot }),
    onSuccess: () => setBoot(undefined),
    onSettled() {
      refresh();
      if (drained) void check.refetch();
    },
  });
  const status = check.isSuccess ? check.data : undefined;
  const restartable = status && ready(status) && status.managed;
  return (
    <>
      {drained && (
        <p className="mt-3 text-muted-foreground" role="status">
          {instruction(status, check.isError)}
        </p>
      )}
      {drained && restartable && (
        <Button
          className="mt-3"
          size="sm"
          variant="outline"
          disabled={check.isFetching || restart.isPending}
          onClick={() => {
            restart.reset();
            setBoot(status.boot);
          }}
        >
          <RotateCw aria-hidden /> Restart managed Loom
        </Button>
      )}
      {restart.isSuccess && <p className="mt-3 text-live" role="status">Loom restarted and is accepting players.</p>}
      {boot && (
        <Confirm
          open
          title="Restart managed Loom?"
          action="Restart Loom"
          pending={restart.isPending}
          error={restart.error}
          disabled={!drained || !restartable || status?.boot !== boot}
          onCancel={() => setBoot(undefined)}
          onConfirm={() => restart.mutate(boot)}
        >
          Harness will stop <strong>{server}</strong> gracefully and wait for the new Loom process to report ready.
        </Confirm>
      )}
    </>
  );
}
