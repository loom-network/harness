import { Input } from "@/components/ui/input";
import type { ListingRow } from "@/lib/server-list";

const columns = ["left", "center", "right"] as const;

export const emptyRow: ListingRow = { left: "", center: "", right: "" };

export function ServerListRow({ name, value, onChange }: {
  name: string;
  value: ListingRow;
  onChange: (row: ListingRow) => void;
}) {
  return (
    <fieldset className="min-w-0">
      <legend className="mb-1 text-sm font-medium">{name}</legend>
      <div className="grid gap-2 sm:grid-cols-3">
        {columns.map((column) => (
          <Input
            key={column}
            aria-label={`${name} ${column}`}
            placeholder={column[0].toUpperCase() + column.slice(1)}
            maxLength={128}
            value={value[column]}
            onChange={(event) => onChange({ ...value, [column]: event.target.value })}
          />
        ))}
      </div>
    </fieldset>
  );
}
