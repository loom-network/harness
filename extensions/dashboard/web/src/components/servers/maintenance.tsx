import { useId, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { ArrowRight, CheckCircle2, Route } from "lucide-react";
import { api } from "@/api";
import { Confirm } from "@/components/confirm";
import { useNetwork } from "@/components/network";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import type { Server } from "@/contract";
import { Restart } from "./restart";

function freeSlots(server: Server) {
  return server.capacity - server.players - server.reserved;
}

function Batch({ server, targets }: { server: Server; targets: Server[] }) {
  const { refresh } = useNetwork();
  const id = useId();
  const [target, setTarget] = useState("");
  const [limit, setLimit] = useState("4");
  const [confirmation, setConfirmation] = useState<{ target: string; limit: number }>();
  const request = useMutation({
    mutationFn: api.evacuate,
    onSuccess() {
      setConfirmation(undefined);
      refresh();
    },
  });
  const route = targets.find((option) => option.id === target);
  const count = Math.min(server.players, Number(limit), route ? freeSlots(route) : 0);
  const changed =
    confirmation && (confirmation.target !== route?.id || confirmation.limit !== count);

  return (
    <>
      {targets.length ? (
        <form
          aria-label="Move a batch"
          method="post"
          action="/api/action"
          className="mt-5 flex flex-wrap items-end gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            request.reset();
            if (count > 0) setConfirmation({ target, limit: count });
          }}
        >
          <div className="grid min-w-0 gap-1.5">
            <label htmlFor={id}>Destination</label>
            <select
              id={id}
              name="target"
              value={route?.id || ""}
              required
              className="h-10 rounded-md border border-input bg-card px-2 focus-visible:outline-2"
              onChange={(event) => setTarget(event.target.value)}
            >
              <option value="" disabled>
                Choose a server
              </option>
              {targets.map((option) => (
                <option value={option.id} key={option.id}>
                  {option.id} · {freeSlots(option)} free
                </option>
              ))}
            </select>
          </div>
          <div className="grid gap-1.5">
            <label htmlFor={id + "-count"}>Batch size (1–16)</label>
            <Input
              id={id + "-count"}
              name="limit"
              type="number"
              min={1}
              max={16}
              required
              value={limit}
              onChange={(event) => setLimit(event.target.value)}
              className="h-10 w-32 bg-card user-invalid:border-destructive"
            />
          </div>
          <Button type="submit" size="lg" disabled={request.isPending}>
            Review batch <ArrowRight aria-hidden />
          </Button>
        </form>
      ) : (
        <p className="mt-3 text-warning">No other server has room for transfers.</p>
      )}
      {request.data && (
        <p role="status" className="mt-4 text-live">
          Queued {request.data.queued} for {request.variables.target}. {request.data.remaining}{" "}
          remaining.
        </p>
      )}
      {confirmation && (
        <Confirm
          open
          title="Move this batch?"
          action="Queue transfers"
          disabled={Boolean(changed)}
          pending={request.isPending}
          error={request.error}
          onCancel={() => setConfirmation(undefined)}
          onConfirm={() => request.mutate({ type: "evacuate", server: server.id, ...confirmation })}
        >
          Move up to {confirmation.limit} {confirmation.limit === 1 ? "player" : "players"} from{" "}
          <strong>{server.id}</strong> to <strong>{confirmation.target}</strong>.
          {changed && (
            <p role="alert" className="mt-3 text-warning">
              Capacity changed. Review the batch again.
            </p>
          )}
        </Confirm>
      )}
    </>
  );
}

export function mayRestart(server: Server) {
  return server.ready && server.draining && server.players === 0 && server.reserved === 0;
}

export function Maintenance({ server }: { server: Server }) {
  const { data, viewer } = useNetwork();
  const safe = mayRestart(server);
  const targets = data.servers.filter(
    (candidate) =>
      candidate.id !== server.id &&
      candidate.ready &&
      !candidate.draining &&
      freeSlots(candidate) > 0,
  );
  const Icon = safe ? CheckCircle2 : Route;
  return (
    <section className="mt-5 border-t pt-4">
      <h2 className="flex items-center gap-2 font-semibold">
        <Icon size={16} aria-hidden className={safe ? "text-live" : ""} />
        {safe ? "Drained" : "Maintenance"}
      </h2>
      <p className="mt-1 text-muted-foreground" role="status">
        {safe
          ? "No players or reservations remain in the latest snapshot."
          : !server.draining
            ? "Drain this server to route new joins elsewhere and move players in batches."
            : "New joins are blocked here. Waiting on " +
              server.players +
              " players and " +
              server.reserved +
              " reservations."}
      </p>
      {server.draining && server.players > 0 && viewer.manage && (
        <Batch server={server} targets={targets} />
      )}
      {viewer.manage && <Restart server={server.id} drained={safe} />}
    </section>
  );
}
