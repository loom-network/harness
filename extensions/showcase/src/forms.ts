import { EventHandler, Events, Listener, type EventCtx, type Form } from "harness";
import { panel, type Action } from "./navigation";
import { sign } from "./collection";
import { previewDialogId } from "./dialogs";

function open(ctx: EventCtx, id: string, fields: Form["fields"]) {
  ctx.ui.form({
    id,
    title: ctx.lang("page.forms"),
    fields,
    return_to_menu: true,
    resume_on_switch: true,
    timeout_ms: 90000,
  });
}

export function forms(ctx: EventCtx, back: Action) {
  const label = ctx.lang("form.label");
  panel(
    ctx,
    "forms",
    [
      [
        "survey",
        "written_book",
        (click) =>
          open(click, "survey", [
            { name: "enabled", label: click.lang("form.enabled"), input: { type: "toggle" } },
            {
              name: "color",
              label: click.lang("form.color"),
              input: { type: "choice", options: ["Gold", "Aqua", "Rose"] },
              when: { field: "enabled", equals: true },
            },
            {
              name: "scale",
              label: click.lang("form.scale"),
              input: { type: "slider", min: 1, max: 5, step: 1 },
            },
            {
              name: "count",
              label: click.lang("form.count"),
              input: { type: "number", min: 1, max: 64 },
            },
          ]),
      ],
      [
        "anvil",
        "anvil",
        (click) =>
          open(click, "anvil", [
            { name: "signature", label, input: { type: "anvil", min: 1, max: 24 } },
          ]),
      ],
      [
        "sign",
        "oak_sign",
        (click) =>
          open(click, "sign", [
            { name: "signature", label, input: { type: "sign", min: 1, max: 64 } },
          ]),
      ],
      [
        "book",
        "writable_book",
        (click) =>
          open(click, "book", [
            { name: "signature", label, input: { type: "book", min: 1, max: 120 } },
          ]),
      ],
      [
        "chat",
        "paper",
        (click) =>
          open(click, "chat", [
            { name: "signature", label, input: { type: "text", min: 1, max: 48 } },
          ]),
      ],
      [
        "choice",
        "lectern",
        (click) =>
          open(click, "choice", [
            {
              name: "season",
              label: click.lang("form.season"),
              input: { type: "dropdown", options: ["Spring", "Summer", "Autumn", "Winter"] },
            },
            {
              name: "weather",
              label: click.lang("form.weather"),
              input: { type: "clickable", options: ["Sunny", "Rainy"] },
            },
          ]),
      ],
    ],
    back,
  );
}

@Listener
class Forms {
  @EventHandler(Events.FormSubmit)
  async submit(ctx: EventCtx) {
    const submission = ctx.interaction?.submission;
    if (!submission || submission.id === previewDialogId) return;
    const { values } = submission;
    if (typeof values.signature === "string") await sign(ctx, values.signature);
    ctx.notify("success", "form.saved", { values: Object.values(values).join(" · ") });
  }

  @EventHandler(Events.FormCancel)
  cancel(ctx: EventCtx) {
    const submission = ctx.interaction?.submission;
    if (submission && submission.id !== previewDialogId) ctx.notify("info", "form.cancelled");
  }
}
