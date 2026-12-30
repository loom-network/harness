import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { Activity, ArrowUpRight, RefreshCcw } from "lucide-react";
import { ApiError, api } from "@/api";
import type { Device } from "@/contract";
import { countdown } from "@/lib/format";
import { changeViewer } from "@/lib/queries";
import { Brand } from "./brand";
import { CopyButton } from "./copy-button";
import { Loading, Trouble } from "./feedback";
import { Button } from "./ui/button";

function temporary(error: Error | null) {
  return error instanceof ApiError ? error.status === 503 : error instanceof TypeError;
}

function Approval({ device, renew }: { device: Device; renew: () => void }) {
  const [now, setNow] = useState(Date.now);
  const seconds = Math.max(0, Math.ceil((device.expiresAt - now) / 1000));
  const command = "/dashboard approve " + device.code;
  const poll = useQuery({
    queryKey: ["pair", "poll", device.expiresAt],
    queryFn: () => api.poll(device.secret),
    enabled: seconds > 0,
    refetchInterval: ({ state }) => {
      if (temporary(state.error)) return 3_000;
      return state.error || state.data ? false : 2_000;
    },
    refetchIntervalInBackground: true,
    refetchOnWindowFocus: false,
    gcTime: 0,
  });
  useEffect(() => {
    if (poll.data) changeViewer(poll.data);
  }, [poll.data]);
  useEffect(() => {
    const handle = window.setInterval(() => setNow(Date.now()), 1_000);
    return () => window.clearInterval(handle);
  }, []);
  if (seconds === 0 || (poll.error && !temporary(poll.error))) {
    return (
      <div className="flex flex-col gap-5">
        <p className="text-muted-foreground" role="status">
          {poll.error?.message || "This code expired. Generate a new one to sign in."}
        </p>
        <Button type="button" size="lg" onClick={renew}>
          <RefreshCcw aria-hidden /> Get a new code
        </Button>
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between text-sm text-muted-foreground">
        <span className="flex items-center gap-2">
          <span className="size-2 rounded-full bg-signal" />
          {poll.error ? "Rechecking approval…" : "Waiting for approval"}
        </span>
        <span>
          Expires in <time className="font-mono text-foreground">{countdown(seconds)}</time>
        </span>
      </div>
      <code className="flex h-15 items-center justify-center whitespace-nowrap rounded-md border border-input bg-card px-2 font-mono text-[min(4vw,1.1rem)] tracking-tight select-all">
        <span>
          /dashboard approve <strong className="text-primary font-semibold">{device.code}</strong>
        </span>
      </code>
      <CopyButton text={command} label="Copy command" />
    </div>
  );
}

export function Pairing() {
  const device = useQuery({
    queryKey: ["pair", "device"],
    queryFn: () => api.device(),
    staleTime: Infinity,
    refetchOnWindowFocus: false,
  });
  return (
    <main className="grid min-h-dvh grid-rows-[minmax(11rem,28dvh)_1fr] bg-background min-[52rem]:grid-rows-1 min-[52rem]:grid-cols-[minmax(30rem,51fr)_49fr]">
      <div className="flex flex-col gap-10 px-[max(1.25rem,6vw)] pt-7 pb-8 min-[52rem]:px-[max(2.5rem,4.2vw)] min-[52rem]:py-10">
        <Brand className="self-start" />
        <section className="mx-auto my-auto w-full max-w-[26rem]">
          <h1 className="text-[2.5rem] leading-[1.12] font-semibold tracking-[-.048em]">
            Link this browser
          </h1>
          <p className="mt-4 mb-8 max-w-[36ch] text-[1.075rem] leading-relaxed text-muted-foreground">
            Join the network in Minecraft and run this command in chat to sign in.
          </p>
          {device.isFetching ? (
            <Loading label="Requesting a sign-in code" />
          ) : device.error ? (
            <Trouble error={device.error} retry={device.refetch} />
          ) : (
            device.data && (
              <Approval key={device.data.expiresAt} device={device.data} renew={device.refetch} />
            )
          )}
          <p className="mt-5 text-sm leading-relaxed text-muted-foreground">
            Only approve a code from your own browser. Your in-game permissions determine dashboard
            access.
          </p>
        </section>
        <Link
          to="/status"
          className="group inline-flex w-fit items-center gap-2 text-sm font-medium text-muted-foreground hover:text-foreground"
        >
          <Activity size={17} aria-hidden /> View network status
          <ArrowUpRight
            size={16}
            className="transition-transform group-hover:-translate-y-0.5 group-hover:translate-x-0.5"
            aria-hidden
          />
        </Link>
      </div>
      <div className="relative row-start-1 overflow-hidden min-[52rem]:row-auto">
        <img
          alt=""
          src="/lookout.png"
          className="absolute inset-0 size-full object-cover object-[center_4%] min-[52rem]:object-[center_28%]"
        />
      </div>
    </main>
  );
}
