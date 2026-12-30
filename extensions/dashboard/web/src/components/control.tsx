import { useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { Ban, Check, ChevronDown, Play, RefreshCcw } from "lucide-react";
import { api } from "@/api";
import type { Action, Server } from "@/contract";
import { useNetwork } from "./network";
import { Button } from "./ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";

function describe(action: Action) {
  switch (action.type) {
    case "proxy-drain":
      return ["Drain proxy", "New logins will pause until you reopen the proxy."];
    case "proxy-reopen":
      return ["Reopen proxy", "The proxy will accept new connections again."];
    case "drain":
      return ["Drain " + action.server, "Stop routing new players here while this server drains."];
    case "reopen":
      return ["Reopen " + action.server, "This server will accept new players once it is ready."];
    case "reload":
      return [
        "Reload Harness",
        "Reload the proxy configuration and all installed addons. Web projects may need to rebuild.",
      ];
  }
}

export function Control({ server }: { server?: Server }) {
  const { viewer, data, refresh } = useNetwork();
  const [action, setAction] = useState<Action>();
  const mutation = useMutation({
    mutationFn: (value: Action) => api.action(value),
    onSuccess: () => refresh(),
  });
  if (!viewer.manage) return null;
  const draining = server?.draining ?? data.draining;
  const toggle: Action = server
    ? { type: draining ? "reopen" : "drain", server: server.id }
    : { type: draining ? "proxy-reopen" : "proxy-drain" };
  const ToggleIcon = draining ? Play : Ban;
  function close() {
    if (mutation.isPending) return;
    setAction(undefined);
    mutation.reset();
  }
  return (
    <>
      {server ? (
        <Button variant="outline" size="sm" onClick={() => setAction(toggle)}>
          <ToggleIcon aria-hidden /> {draining ? "Reopen server" : "Drain server"}
        </Button>
      ) : (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button aria-label="Proxy actions" className="gap-1.5 bg-foreground hover:bg-foreground/85">
              Proxy <ChevronDown aria-hidden />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem onSelect={() => setAction(toggle)}>
              <ToggleIcon aria-hidden /> {describe(toggle)[0]}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => setAction({ type: "reload" })}>
              <RefreshCcw aria-hidden /> Reload Harness
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      )}
      <Dialog
        open={Boolean(action)}
        onOpenChange={(open) => {
          if (!open) close();
        }}
      >
        {action && (
          <DialogContent showCloseButton={!mutation.isPending}>
            <DialogHeader>
              <DialogTitle>
                {mutation.isSuccess ? "Action complete" : describe(action)[0] + "?"}
              </DialogTitle>
              <DialogDescription>
                {mutation.isSuccess ? "Harness accepted the change." : describe(action)[1]}
              </DialogDescription>
            </DialogHeader>
            {mutation.error && (
              <p role="alert" className="text-sm text-destructive">
                {mutation.error.message}
              </p>
            )}
            <DialogFooter>
              {mutation.isSuccess ? (
                <DialogClose asChild>
                  <Button>
                    <Check aria-hidden /> Done
                  </Button>
                </DialogClose>
              ) : (
                <>
                  <DialogClose asChild>
                    <Button variant="outline" disabled={mutation.isPending}>
                      Cancel
                    </Button>
                  </DialogClose>
                  <Button disabled={mutation.isPending} onClick={() => mutation.mutate(action)}>
                    {mutation.isPending ? "Applying…" : describe(action)[0]}
                  </Button>
                </>
              )}
            </DialogFooter>
          </DialogContent>
        )}
      </Dialog>
    </>
  );
}
