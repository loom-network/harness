import { useEffect, useId, useRef, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { RotateCcw } from "lucide-react";
import { ApiError, api } from "@/api";
import { Confirm } from "@/components/confirm";
import { useNetwork } from "@/components/network";
import { Button } from "@/components/ui/button";
import type { Diff, Manifest, Settings } from "@/lib/operations";
import { Comparison, Field, FieldError, readChanges } from "./fields";

type Review = { rollback: true } | { rollback: false; diff: Diff; changes: Settings };

export function Editor({ addon }: { addon: Manifest }) {
  const id = useId();
  const { refresh } = useNetwork();
  const form = useRef<HTMLFormElement>(null);
  const [draft, setDraft] = useState<Manifest>();
  const [review, setReview] = useState<Review>();
  const [issue, setIssue] = useState<{ field?: string; message: string }>();
  const [notice, setNotice] = useState("");
  const base = draft || addon;
  const stale = addon.revision !== base.revision;
  const version = { name: base.name, revision: base.revision };

  function report(error: Error) {
    const field =
      error instanceof FieldError || error instanceof ApiError ? error.field : undefined;
    const input = field && form.current?.elements.namedItem(field);
    setIssue({ field: input ? field : undefined, message: error.message });
  }

  const preview = useMutation({
    mutationFn: (changes: Settings) => api.settings({ ...version, changes, apply: false }),
    onError: report,
    onSuccess: (diff, changes) => setReview({ rollback: false, diff, changes }),
  });
  const commit = useMutation({
    mutationFn: async (change: Review) => {
      if (change.rollback) await api.rollback(version);
      else await api.settings({ ...version, changes: change.changes, apply: true });
    },
    onSuccess: (_, change) => {
      setNotice(change.rollback ? "Previous settings restored." : "Settings applied.");
      setDraft(undefined);
      setReview(undefined);
    },
    onSettled: () => refresh(),
  });

  useEffect(() => {
    if (!issue?.field || preview.isPending) return;
    const input = form.current?.elements.namedItem(issue.field);
    if (input instanceof HTMLElement) input.focus();
  }, [issue, preview.isPending]);

  function submit() {
    setNotice("");
    setIssue(undefined);
    commit.reset();
    if (!form.current || stale) return;
    try {
      const changes = readChanges(base, form.current);
      if (!Object.keys(changes).length) setNotice("No values have changed.");
      else preview.mutate(changes);
    } catch (error) {
      report(error instanceof Error ? error : new Error("Check the settings and try again."));
    }
  }

  return (
    <section className="min-w-0">
      <div className="mb-3 flex items-center justify-between gap-3">
        <h3 id={id} className="font-semibold">
          Settings
        </h3>
        <span className="font-mono text-xs text-muted-foreground">Revision {addon.revision}</span>
      </div>
      {stale ? (
        <div className="space-y-3">
          <p role="alert">
            Settings changed while you were editing. Load the latest revision to continue.
          </p>
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              setDraft(undefined);
              setReview(undefined);
              setIssue(undefined);
            }}
          >
            Load latest revision
          </Button>
        </div>
      ) : (
        <form
          key={base.revision}
          ref={form}
          aria-labelledby={id}
          method="post"
          action="/api/settings"
          onSubmit={(event) => {
            event.preventDefault();
            submit();
          }}
          onChange={() => {
            setDraft(base);
            setIssue(undefined);
            setNotice("");
          }}
        >
          <fieldset disabled={preview.isPending || commit.isPending} className="grid min-w-0 gap-4">
            <legend className="sr-only">Editable settings</legend>
            {base.editable.map((name) => (
              <Field
                key={name}
                name={name}
                value={base.settings[name]}
                error={issue?.field === name ? issue.message : undefined}
              />
            ))}
            {!base.editable.length && (
              <p className="text-muted-foreground">No editable settings.</p>
            )}
            {issue && !issue.field && (
              <p role="alert" className="text-destructive">
                {issue.message}
              </p>
            )}
            <div className="flex flex-wrap gap-2">
              {base.editable.length > 0 && (
                <Button type="submit">
                  {preview.isPending ? "Validating…" : "Preview changes"}
                </Button>
              )}
              {base.rollbackAvailable && (
                <Button
                  type="button"
                  variant="outline"
                  onClick={() => {
                    commit.reset();
                    setReview({ rollback: true });
                  }}
                >
                  <RotateCcw aria-hidden /> Roll back
                </Button>
              )}
            </div>
          </fieldset>
        </form>
      )}
      {notice && (
        <p role="status" className="mt-3">
          {notice}
        </p>
      )}
      {review && (
        <Confirm
          open
          title={review.rollback ? "Restore previous settings?" : "Apply these changes?"}
          action={review.rollback ? "Restore settings" : "Apply changes"}
          pending={commit.isPending}
          error={commit.error}
          disabled={stale}
          onCancel={() => setReview(undefined)}
          onConfirm={() => commit.mutate(review)}
        >
          {stale ? (
            "Settings changed. Load the latest revision before continuing."
          ) : review.rollback ? (
            "This will replace the current settings for " + base.name + "."
          ) : (
            <>
              Review the changes to <strong>{base.name}</strong>.<Comparison diff={review.diff} />
            </>
          )}
        </Confirm>
      )}
    </section>
  );
}
