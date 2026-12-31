import { useId, useMemo, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { api } from "@/api";
import { useNetwork } from "@/components/network";
import { useReport, Report } from "@/components/report";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import type { ListingRow, ServerList } from "@/lib/server-list";
import { emptyRow, ServerListRow } from "./server-list-row";
import { ServerListPreview } from "./listing-preview";

const variables = ["{online}", "{max}", "{total_players}", "{capacity}", "{ready_servers}", "{route}", "{version}"];

function update(rows: ListingRow[], index: number, row: ListingRow) {
  return rows.map((value, position) => (position === index ? row : value));
}

function nonblank(row: ListingRow) {
  return Boolean(row.left || row.center || row.right);
}

function Editor({ initial, close, saved }: { initial: ServerList; close: () => void; saved: () => void }) {
  const id = useId();
  const [revision] = useState(initial.revision);
  const [motd, setMotd] = useState(() => [initial.settings.motd[0] ?? emptyRow, initial.settings.motd[1] ?? emptyRow]);
  const [hover, setHover] = useState(initial.settings.playerList);
  const [online, setOnline] = useState(initial.settings.online?.toString() ?? "");
  const [max, setMax] = useState(initial.settings.max?.toString() ?? "");
  const request = useMutation({ mutationFn: api.saveServerList, onSuccess: saved });
  const draft = useMemo(() => ({ revision, settings: {
    motd: nonblank(motd[1]) ? motd : nonblank(motd[0]) ? [motd[0]] : [],
    playerList: hover,
    online: online === "" ? null : Number(online),
    max: max === "" ? null : Number(max),
  } }), [revision, motd, hover, online, max]);

  return (
    <Dialog open onOpenChange={(open) => { if (!open && !request.isPending) close(); }}>
      <DialogContent className="flex max-h-[94dvh] max-w-[calc(100%-1rem)] flex-col gap-0 overflow-hidden p-0 transition-none sm:max-w-[min(96vw,86rem)]">
        <DialogHeader className="shrink-0 border-b px-5 py-4 pr-12 sm:px-6 sm:pr-12">
          <DialogTitle>Minecraft server list</DialogTitle>
          <DialogDescription>Use MiniMessage for formatting. Leave counts blank to display live values.</DialogDescription>
        </DialogHeader>
        <form className="flex min-h-0 flex-col" onSubmit={(event) => {
          event.preventDefault();
          request.mutate(draft);
        }}>
          <div className="grid min-h-0 gap-6 overflow-y-auto px-4 py-5 sm:px-6 lg:grid-cols-[minmax(0,1fr)_minmax(22rem,0.55fr)] lg:items-start">
            <div className="min-w-0 lg:sticky lg:top-0 lg:order-2"><ServerListPreview draft={draft} /></div>
            <div className="grid min-w-0 gap-5">
              <div className="grid gap-3">
                {motd.map((row, index) => (
                  <ServerListRow key={index} name={`MOTD line ${index + 1}`} value={row}
                    onChange={(value) => setMotd(update(motd, index, value))} />
                ))}
              </div>
              <div className="grid grid-cols-2 gap-3">
                <label className="grid gap-1 text-sm" htmlFor={id + "-online"}>
                  Displayed online
                  <Input id={id + "-online"} type="number" min={0} max={2147483647} step={1}
                    placeholder="Live players" value={online} onChange={(event) => setOnline(event.target.value)} />
                </label>
                <label className="grid gap-1 text-sm" htmlFor={id + "-max"}>
                  Displayed max
                  <Input id={id + "-max"} type="number" min={0} max={2147483647} step={1}
                    placeholder="Live capacity" value={max} onChange={(event) => setMax(event.target.value)} />
                </label>
              </div>
              <div className="grid gap-3">
                <h3 className="font-medium">Player count hover</h3>
                {hover.map((row, index) => (
                  <div key={index} className="grid min-w-0 items-start gap-2 sm:grid-cols-[minmax(0,1fr)_auto]">
                    <ServerListRow name={`Hover line ${index + 1}`} value={row}
                      onChange={(value) => setHover(update(hover, index, value))} />
                    <Button className="w-fit sm:mt-6" type="button" variant="ghost" aria-label={`Remove hover line ${index + 1}`}
                      onClick={() => setHover(hover.filter((_, position) => index !== position))}>Remove</Button>
                  </div>
                ))}
                <Button className="w-fit" type="button" variant="outline" disabled={hover.length === 12}
                  onClick={() => setHover([...hover, emptyRow])}>Add hover line</Button>
              </div>
              <div className="flex flex-wrap gap-2 text-xs text-muted-foreground" aria-label="Available variables">
                {variables.map((variable) => <code key={variable} className="rounded bg-muted px-1.5 py-1">{variable}</code>)}
              </div>
            </div>
          </div>
          <div className="flex shrink-0 flex-wrap items-center justify-end gap-3 border-t px-4 py-3 sm:px-6">
            {request.error && <p className="mr-auto text-sm text-destructive" role="alert">{request.error.message}</p>}
            <Button type="button" variant="outline" onClick={close} disabled={request.isPending}>Cancel</Button>
            <Button type="submit" disabled={request.isPending}>{request.isPending ? "Saving…" : "Save server list"}</Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function Listing() {
  const { refresh } = useNetwork();
  const result = useReport(["server-list"], api.serverList);
  const [editing, setEditing] = useState<ServerList>();
  const [saved, setSaved] = useState(false);
  return (
    <section className="mb-6 flex flex-wrap items-center justify-between gap-3 rounded-lg border bg-card p-4">
      <h2 className="font-semibold">Minecraft server list</h2>
      <Report result={result} label="Loading server list settings">
        {(data) => <>
          {saved && <p className="text-sm text-live" role="status">Server list updated.</p>}
          <Button variant="outline" onClick={() => { setEditing(data); setSaved(false); }}>Edit server list</Button>
        </>}
      </Report>
      {editing && <Editor initial={editing} close={() => setEditing(undefined)} saved={() => {
        setEditing(undefined);
        setSaved(true);
        void result.refetch();
        refresh();
      }} />}
    </section>
  );
}
