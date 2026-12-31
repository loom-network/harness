import { ArrowRight, ShieldCheck } from "lucide-react";
import { Link } from "@tanstack/react-router";
import { api } from "@/api";
import { CopyButton } from "@/components/copy-button";
import { Report, useReport } from "@/components/report";
import { elapsed, formatDate } from "@/lib/format";
import type { Inspection, KnownPlayer } from "@/lib/operations";

function History({ transfers }: Pick<Inspection, "transfers">) {
  return (
    <section>
      <h3 className="mb-3 font-semibold">Server history</h3>
      {!transfers.length && <p className="text-muted-foreground">No recorded connections.</p>}
      <ol className="max-h-64 overflow-auto">
        {transfers.map((event, index) => (
          <li
            className="flex flex-wrap items-center gap-x-5 gap-y-1 border-t py-2"
            key={event.time + "-" + index}
          >
            <time className="w-32 text-xs text-muted-foreground">{formatDate(event.time)}</time>
            <span className="w-20 capitalize">{event.kind}</span>
            <span className="inline-flex items-center gap-2 font-mono text-xs">
              {event.source && (
                <>
                  {event.source}
                  <ArrowRight size={14} aria-label="to" />
                </>
              )}
              {event.destination || "—"}
            </span>
            <span className="ml-auto font-mono text-xs">{elapsed(event.elapsedMs * 1000)}</span>
            <span className={event.success ? "text-live" : "text-destructive"}>
              {event.success ? "Succeeded" : "Failed"}
            </span>
            {event.traceId && <Link className="text-xs underline" to="/routing" search={{ trace: event.traceId }}>Trace</Link>}
          </li>
        ))}
      </ol>
    </section>
  );
}

function Permissions({ report }: { report: Inspection }) {
  return (
    <section>
      <h3 className="flex items-center gap-2 font-semibold">
        <ShieldCheck size={16} aria-hidden />
        Effective permissions
      </h3>
      <p className="mt-2 mb-3 text-muted-foreground">
        {report.online ? "Current" : "Last recorded"} access
        {report.server && (
          <>
            {" "}
            on <strong>{report.server}</strong>
          </>
        )}
      </p>
      {report.operator && <p className="mb-2 font-medium text-live">Operator · All commands</p>}
      {!report.permissions.length && !report.operator && (
        <p className="text-muted-foreground">No permissions recorded.</p>
      )}
      <ul className="max-h-40 space-y-1 overflow-auto break-all font-mono text-xs">
        {report.permissions.map((permission) => (
          <li key={permission}>{permission}</li>
        ))}
      </ul>
    </section>
  );
}

function Denials({ denials }: Pick<Inspection, "denials">) {
  return (
    <section>
      <h3 className="mb-2 font-semibold">Denied commands</h3>
      {!denials.length && <p className="text-muted-foreground">No denied commands recorded.</p>}
      <ol className="max-h-52 divide-y overflow-auto">
        {denials.map((entry, index) => (
          <li key={entry.time + "-" + index} className="mb-3 space-y-1 pb-3 last:mb-0">
            <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
              <code className="break-all text-sm text-destructive">
                {entry.command.startsWith("/") ? "" : "/"}
                {entry.command}
              </code>
              <span className="text-xs text-muted-foreground">
                {entry.server} · <time>{formatDate(entry.time)}</time>
              </span>
            </div>
            <p className="break-words">{entry.reason}</p>
            {entry.permission && (
              <p className="break-all text-muted-foreground">
                Requires <code className="text-xs">{entry.permission}</code>
              </p>
            )}
          </li>
        ))}
      </ol>
    </section>
  );
}

export function Inspector({ player }: { player: KnownPlayer }) {
  const inspector = useReport(["inspect", player.id], () => api.inspect(player.id), 5_000);
  return (
    <section>
      <div className="flex flex-wrap items-center justify-between gap-2 border-b pb-3">
        <h2 className="section-title">{player.name}</h2>
        <div className="flex items-center gap-2 break-all font-mono text-xs text-muted-foreground">
          {player.id} <CopyButton label="Copy UUID" text={player.id} compact />
        </div>
      </div>
      <div className="pt-5">
        <Report result={inspector} label="Reading permissions and server history">
          {(report) => (
            <>
              <div className="mb-6 grid gap-5 md:grid-cols-[1fr_1.5fr]">
                <Permissions report={report} />
                <Denials denials={report.denials} />
              </div>
              <History transfers={report.transfers} />
            </>
          )}
        </Report>
      </div>
    </section>
  );
}
