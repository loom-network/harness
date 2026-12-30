import { useId } from "react";
import { z } from "zod";
import { Input } from "@/components/ui/input";
import type { Diff, Manifest, Settings } from "@/lib/operations";

export class FieldError extends Error {
  constructor(
    readonly field: string,
    message: string,
  ) {
    super(message);
  }
}

function decode(name: string, previous: Settings[string], input: string | null) {
  if (typeof previous === "boolean") return input === "on";
  if (typeof previous === "string") return input ?? "";
  if (typeof previous === "number") {
    const value = Number(input);
    if (input && Number.isFinite(value)) return value;
    throw new FieldError(name, "Enter a number.");
  }
  try {
    return z.json().parse(JSON.parse(input || ""));
  } catch {
    throw new FieldError(name, "Enter a valid JSON value.");
  }
}

export function readChanges(addon: Manifest, form: HTMLFormElement): Settings {
  const data = new FormData(form);
  const changes: Settings = Object.create(null);
  for (const name of addon.editable) {
    const previous = addon.settings[name];
    const raw = data.get(name);
    const next = decode(name, previous, typeof raw === "string" ? raw : null);
    if (JSON.stringify(previous) !== JSON.stringify(next)) changes[name] = next;
  }
  return changes;
}

type FieldProps = { name: string; value: Settings[string]; error?: string };

export function Field({ name, value, error }: FieldProps) {
  const id = useId();
  const props = {
    id,
    name,
    "aria-invalid": Boolean(error),
    "aria-describedby": error ? id + "-error" : undefined,
  };
  const label = (
    <label htmlFor={id} className="break-all font-mono text-xs font-medium">
      {name}
    </label>
  );
  return (
    <div className="grid gap-1.5">
      {typeof value === "boolean" ? (
        <div className="flex items-center gap-2">
          <input
            {...props}
            type="checkbox"
            className="size-5 accent-primary"
            defaultChecked={value}
          />
          {label}
        </div>
      ) : typeof value === "string" || typeof value === "number" ? (
        <>
          {label}
          <Input
            {...props}
            type={typeof value === "number" ? "number" : "text"}
            required={typeof value === "number"}
            step={typeof value === "number" ? "any" : undefined}
            className="bg-card user-invalid:border-destructive"
            defaultValue={value}
            autoComplete="off"
            spellCheck={false}
          />
        </>
      ) : (
        <>
          {label}
          <textarea
            {...props}
            rows={4}
            required
            spellCheck={false}
            autoComplete="off"
            defaultValue={JSON.stringify(value, null, 2)}
            className="w-full rounded-md border border-input bg-card p-3 font-mono text-sm focus-visible:outline-2 aria-invalid:border-destructive"
          />
        </>
      )}
      {error && (
        <span id={id + "-error"} role="alert" className="text-destructive">
          {error}
        </span>
      )}
    </div>
  );
}

export function Comparison({ diff }: { diff: Diff }) {
  const names = [...new Set([...Object.keys(diff.before), ...Object.keys(diff.after)])];
  return (
    <dl className="mt-4 space-y-3">
      {names
        .filter((name) => JSON.stringify(diff.before[name]) !== JSON.stringify(diff.after[name]))
        .map((name) => (
          <div key={name} className="grid gap-1 break-all font-mono text-xs">
            <dt className="font-medium text-foreground">{name}</dt>
            <dd className="text-destructive">− {JSON.stringify(diff.before[name]) ?? "Unset"}</dd>
            <dd className="text-live">+ {JSON.stringify(diff.after[name]) ?? "Unset"}</dd>
          </div>
        ))}
    </dl>
  );
}
