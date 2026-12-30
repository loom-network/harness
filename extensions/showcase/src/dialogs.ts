import { EventHandler, Events, Listener, type EventCtx } from "harness";

export const previewDialogId = "showcase_preview";

export function openDialog(ctx: EventCtx) {
  ctx.ui.form({
    id: previewDialogId,
    title: ctx.lang("dialog.title"),
    return_to_menu: true,
    timeout_ms: 90000,
    fields: [
      { name: "stars", label: ctx.lang("dialog.stars"), input: { type: "toggle" } },
      {
        name: "exhibit",
        label: ctx.lang("dialog.exhibit"),
        input: { type: "choice", options: ["Moonlake", "Moonrise", "Panorama"] },
      },
      {
        name: "brightness",
        label: ctx.lang("dialog.brightness"),
        input: { type: "slider", min: 1, max: 5, step: 1 },
      },
      { name: "note", label: ctx.lang("dialog.note"), input: { type: "text", max: 32 } },
    ],
  });
}

@Listener
class Dialogs {
  @EventHandler(Events.FormSubmit)
  submit(ctx: EventCtx) {
    const submission = ctx.interaction?.submission;
    if (submission?.id !== previewDialogId) return;
    const { stars, exhibit, brightness, note } = submission.values;
    ctx.ui.chat(
      ctx.adventure.join(
        ctx.lang("dialog.submitted", { exhibit, brightness }),
        ctx.lang(stars ? "dialog.stars_on" : "dialog.stars_off"),
      ),
    );
    if (typeof note === "string" && note.trim()) {
      ctx.ui.chat(ctx.lang("dialog.preview_note", { note }));
    }
  }

  @EventHandler(Events.FormCancel)
  cancel(ctx: EventCtx) {
    if (ctx.interaction?.submission?.id === previewDialogId) {
      ctx.notify("info", "dialog.cancelled");
    }
  }
}
