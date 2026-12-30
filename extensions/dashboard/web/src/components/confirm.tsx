import type { ReactNode } from "react";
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

interface ConfirmProps {
  title: string;
  action: string;
  children: ReactNode;
  open: boolean;
  pending: boolean;
  disabled?: boolean;
  error?: Error | null;
  onCancel: () => void;
  onConfirm: () => void;
}

export function Confirm(props: ConfirmProps) {
  return (
    <Dialog open={props.open} onOpenChange={(open) => !open && !props.pending && props.onCancel()}>
      <DialogContent showCloseButton={false} className="max-h-[90dvh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="leading-snug break-words">{props.title}</DialogTitle>
          <DialogDescription asChild>
            <div>{props.children}</div>
          </DialogDescription>
        </DialogHeader>
        {props.error && (
          <p role="alert" className="text-sm text-destructive">
            {props.error.message}
          </p>
        )}
        <DialogFooter>
          <DialogClose asChild>
            <Button type="button" variant="outline" disabled={props.pending}>
              Cancel
            </Button>
          </DialogClose>
          <Button
            type="button"
            onClick={props.onConfirm}
            disabled={props.pending || props.disabled}
          >
            {props.pending ? "Applying…" : props.action}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
