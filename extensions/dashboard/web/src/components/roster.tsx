import { Fragment, useId, useState, type ReactNode } from "react";
import {
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  getPaginationRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type SortingState,
} from "@tanstack/react-table";
import {
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  ChevronLeft,
  ChevronRight,
  Search,
  X,
} from "lucide-react";
import { number } from "@/lib/format";
import { Button } from "./ui/button";
import { Input } from "./ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "./ui/table";

type RosterProps<T> = {
  name: string;
  data: T[];
  columns: ColumnDef<T>[];
  identify: (item: T, index: number) => string;
  details?: (item: T) => ReactNode;
  empty: string;
  compact?: boolean;
};

export function Roster<T>({
  name,
  data,
  columns,
  identify,
  details,
  empty,
  compact,
}: RosterProps<T>) {
  const id = useId();
  const [search, setSearch] = useState("");
  const [sorting, setSorting] = useState<SortingState>([]);
  const [expanded, setExpanded] = useState<string>();
  const [page, setPage] = useState(0);
  const size = compact ? 6 : 12;
  const table = useReactTable({
    columns,
    data,
    getRowId: identify,
    enableMultiSort: false,
    enableSortingRemoval: false,
    sortDescFirst: false,
    getColumnCanGlobalFilter: () => true,
    state: { sorting, globalFilter: search, pagination: { pageIndex: page, pageSize: size } },
    autoResetPageIndex: false,
    onSortingChange: (next) => {
      setSorting(next);
      setPage(0);
    },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
    globalFilterFn: "includesString",
  });
  const total = table.getFilteredRowModel().rows.length;
  const pages = table.getPageCount();
  if (page > 0 && page >= pages) setPage(Math.max(0, pages - 1));
  function searchFor(value: string) {
    setSearch(value);
    setPage(0);
    setExpanded(undefined);
  }
  return (
    <div className="min-w-0">
      {!compact && (
        <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
          <search className="relative w-full sm:w-72">
            <Search
              aria-hidden
              className="absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
            />
            <Input
              type="search"
              name="filter"
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
              aria-label={"Search " + name}
              placeholder={"Search " + name}
              value={search}
              onChange={(event) => searchFor(event.target.value)}
              className="h-10 bg-card px-9 [&::-webkit-search-cancel-button]:hidden"
            />
            {search && (
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label="Clear search"
                className="absolute top-1 right-1"
                onClick={() => searchFor("")}
              >
                <X aria-hidden />
              </Button>
            )}
          </search>
          <span role="status" className="text-sm text-muted-foreground">
            {search ? number(total) + " of " : ""}
            {number(data.length)} {data.length === 1 ? name.slice(0, -1) : name}
          </span>
        </div>
      )}
      <div className="@container overflow-hidden rounded-lg border bg-card">
        <Table aria-labelledby={id}>
          <caption id={id} className="sr-only">
            {name}
          </caption>
          <TableHeader>
            {table.getHeaderGroups().map((group) => (
              <TableRow key={group.id} className="bg-muted/50 hover:bg-muted/50">
                {group.headers.map(({ column, id: key }) => {
                  const sort = column.getIsSorted();
                  const Icon = sort === "asc" ? ArrowUp : sort === "desc" ? ArrowDown : ArrowUpDown;
                  const label = String(column.columnDef.header);
                  return (
                    <TableHead
                      key={key}
                      scope="col"
                      aria-sort={sort ? (sort === "asc" ? "ascending" : "descending") : undefined}
                      className="px-4 first:pl-5 last:pr-5 text-xs font-medium text-muted-foreground"
                    >
                      {column.getCanSort() ? (
                        <Button
                          type="button"
                          aria-description="Sortable"
                          variant="ghost"
                          size="sm"
                          onClick={column.getToggleSortingHandler()}
                          className="-mx-2 h-10 gap-1.5 px-2 text-xs hover:bg-transparent has-[>svg]:px-2"
                        >
                          {label}
                          <Icon
                            aria-hidden
                            className={sort ? "size-3.5 text-primary" : "size-3.5 opacity-60"}
                          />
                        </Button>
                      ) : (
                        label
                      )}
                    </TableHead>
                  );
                })}
              </TableRow>
            ))}
          </TableHeader>
          <TableBody>
            {table.getRowModel().rows.map((row) => {
              const open = expanded === row.id;
              return (
                <Fragment key={row.id}>
                  <TableRow>
                    {row.getVisibleCells().map((cell, index) => {
                      const content = flexRender(cell.column.columnDef.cell, cell.getContext());
                      return (
                        <TableCell
                          key={cell.id}
                          className="px-4 py-4 font-mono text-[.82rem] first:pl-5 last:pr-5"
                        >
                          {details && index === 0 ? (
                            <button
                              type="button"
                              aria-expanded={open}
                              aria-controls={open ? id + row.id : undefined}
                              onClick={() => setExpanded(open ? undefined : row.id)}
                              className="flex min-h-7 items-center gap-2 rounded-sm text-left text-sm hover:text-primary focus-visible:outline-2"
                            >
                              <ChevronRight
                                className={
                                  "size-4 transition-transform " + (open ? "rotate-90" : "")
                                }
                                aria-hidden
                              />
                              {content}
                            </button>
                          ) : (
                            content
                          )}
                        </TableCell>
                      );
                    })}
                  </TableRow>
                  {details && open && (
                    <TableRow className="bg-background/70 hover:bg-background/70">
                      <TableCell
                        id={id + row.id}
                        colSpan={columns.length}
                        className="p-0 whitespace-normal"
                      >
                        <div className="sticky left-0 w-[100cqi] p-5">{details(row.original)}</div>
                      </TableCell>
                    </TableRow>
                  )}
                </Fragment>
              );
            })}
            {!total && (
              <TableRow>
                <TableCell
                  colSpan={columns.length}
                  className="h-32 px-5 text-center whitespace-normal text-muted-foreground"
                >
                  {search ? "No matching " + name + "." : empty}
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </div>
      {pages > 1 && (
        <div className="mt-4 flex items-center justify-end gap-3">
          <span className="text-sm text-muted-foreground" aria-live="polite">
            Page {page + 1} of {pages}
          </span>
          <Button
            size="icon-sm"
            variant="outline"
            disabled={page === 0}
            aria-label="Previous page"
            onClick={() => setPage(page - 1)}
          >
            <ChevronLeft aria-hidden />
          </Button>
          <Button
            size="icon-sm"
            variant="outline"
            disabled={page >= pages - 1}
            aria-label="Next page"
            onClick={() => setPage(page + 1)}
          >
            <ChevronRight aria-hidden />
          </Button>
        </div>
      )}
    </div>
  );
}
