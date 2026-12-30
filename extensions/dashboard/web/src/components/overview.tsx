import { Link } from "@tanstack/react-router";
import { ArrowRight, CircleCheck, CirclePause, TriangleAlert } from "lucide-react";
import type { Snapshot } from "@/contract";
import { number } from "@/lib/format";
import { Control } from "./control";
import { AlertSummary } from "./incidents/summary";
import { PageHeading } from "./section";
import { ServerList } from "./server-list";
import { SignalChart } from "./signal-chart";
import { Button } from "./ui/button";

function HealthSummary({ data }: { data: Snapshot }) {
  const { servers, draining } = data;
  const available = servers.filter((server) => server.ready && !server.draining);
  const players = servers.reduce((sum, server) => sum + server.players, 0);
  const slots = servers.reduce((sum, server) => sum + server.capacity, 0);
  const queued = servers.reduce((sum, server) => sum + server.queue, 0);
  const pressure = servers.some((server) => server.overloaded > 0);
  const state = draining
    ? "Proxy draining"
    : !available.length
      ? "No servers ready"
      : pressure
        ? "High server load"
        : available.length < servers.length
          ? "Limited capacity"
          : "Accepting players";
  const Icon = draining ? CirclePause : state === "Accepting players" ? CircleCheck : TriangleAlert;

  return (
    <section className="relative isolate flex flex-col justify-between overflow-hidden rounded-lg bg-foreground p-6 text-card sm:p-7">
      <img
        src="/lookout.png"
        alt=""
        className="absolute inset-y-0 -right-6 -z-10 h-full w-4/5 object-cover object-[center_20%] opacity-50 saturate-60 [mask-image:radial-gradient(ellipse_64%_47%_at_61%_42%,black_0%,transparent_100%)]"
      />
      <div className="flex items-center justify-between gap-2 text-sm">
        <h2 className="font-medium">Network capacity</h2>
        <span className="inline-flex items-center gap-1.5 text-xs text-card/80">
          <Icon
            size={15}
            className={state === "Accepting players" ? "text-[#92d1ae]" : "text-[#ffb870]"}
            aria-hidden
          />
          {state}
        </span>
      </div>
      <div className="my-8">
        <p className="flex items-baseline gap-2">
          <span className="text-[3.5rem] font-medium leading-none tracking-[-.065em]">
            {number(players)}
          </span>
          <span className="text-card/70">/ {number(slots)} players</span>
        </p>
        <div
          className="mt-5 h-3 bg-card/20 [mask-image:repeating-linear-gradient(90deg,black_0_5px,transparent_5px_7px)]"
          aria-hidden
        >
          <div
            className="h-full bg-[#ff844a]"
            style={{ width: slots ? Math.min(100, (players / slots) * 100) + "%" : 0 }}
          />
        </div>
      </div>
      <dl className="flex flex-wrap items-start justify-between gap-4 border-t border-card/20 pt-4 text-sm">
        <div>
          <dt className="text-card/70">Ready servers</dt>
          <dd className="mt-1 font-mono">
            {available.length} / {servers.length}
          </dd>
        </div>
        <div>
          <dt className="text-card/70">Queued</dt>
          <dd className="mt-1 font-mono">{number(queued)}</dd>
        </div>
        <div>
          <dt className="text-card/70">Lobby</dt>
          <dd className="mt-1 max-w-28 truncate font-mono" title={data.lobby}>
            {data.lobby || "—"}
          </dd>
        </div>
      </dl>
    </section>
  );
}

type OverviewProps = { data: Snapshot; refresh: () => void; preview?: boolean };

export function Overview({ data, refresh, preview = false }: OverviewProps) {
  return (
    <>
      <PageHeading
        title={preview ? "Network status" : "Overview"}
        time={data.time}
        refresh={refresh}
      >
        {!preview && <Control />}
      </PageHeading>
      {!preview && <AlertSummary />}
      <div className="grid gap-4 lg:grid-cols-[minmax(21rem,1fr)_1.9fr]">
        <HealthSummary data={data} />
        <SignalChart data={data} />
      </div>
      <div className="flex items-center justify-between gap-4 pt-8 pb-4">
        <h2 className="section-title">Servers</h2>
        {!preview && (
          <Button variant="ghost" size="sm" asChild>
            <Link to="/servers">
              View all servers <ArrowRight aria-hidden />
            </Link>
          </Button>
        )}
      </div>
      <ServerList servers={data.servers} compact />
      {!preview && (
        <div className="mt-8 flex flex-wrap justify-between gap-3 border-t pt-4 text-sm text-muted-foreground">
          <span className="font-mono text-xs">Revision {number(data.revision)}</span>
          <Link to="/addons" className="flex items-center gap-2 hover:text-foreground">
            {number(data.addons.length)} loaded {data.addons.length === 1 ? "addon" : "addons"}{" "}
            <ArrowRight size={15} aria-hidden />
          </Link>
        </div>
      )}
    </>
  );
}
