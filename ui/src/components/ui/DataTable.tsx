import {
  createSortedRowModel,
  rowSortingFeature,
  sortFn_alphanumeric,
  sortFn_basic,
  sortFn_text,
  tableFeatures,
  useTable,
  type ColumnDef,
  type RowData,
  type SortingState,
} from "@tanstack/react-table";
import { ArrowDown, ArrowUp } from "lucide-react";
import { useRef, type ComponentProps, type Key, type ReactNode } from "react";
import { m } from "@/paraglide/messages.js";
import { useStored } from "@/utils/stored";
import { cn } from "@/components/ui/cn";

const COLUMN_MIN_WIDTH = 24;
const COLUMN_STEP = 16;

const features = tableFeatures({
  rowSortingFeature,
  sortedRowModel: createSortedRowModel(),
  sortFns: { alphanumeric: sortFn_alphanumeric, basic: sortFn_basic, text: sortFn_text },
});

export interface DataHead<T> {
  id: string;
  label: string;
  head?: ReactNode;
  sort?: (row: T) => string | number | null | undefined;
  end?: boolean;
  className?: string;
}

export interface DataColumn<T> extends DataHead<T> {
  cell: (row: T) => ReactNode;
  cellClassName?: string;
}

interface Layout {
  widths: Record<string, number> | null;
  sorting: SortingState;
}

function isWidths(widths: unknown): widths is Record<string, number> {
  return typeof widths === "object" && widths !== null && Object.values(widths).every((width) => typeof width === "number" && width >= COLUMN_MIN_WIDTH);
}

function savedLayout(saved: unknown): Layout | null {
  if (typeof saved !== "object" || saved === null) return null;
  const { widths, sorting } = saved as { widths?: unknown; sorting?: unknown };
  const sizes = isWidths(widths) ? widths : null;
  const order = Array.isArray(sorting) && sorting.every((sort: unknown) => typeof sort === "object" && sort !== null && "id" in sort && typeof sort.id === "string" && "desc" in sort && typeof sort.desc === "boolean")
    ? sorting as SortingState
    : [];
  return sizes || order.length > 0 ? { widths: sizes, sorting: order } : null;
}

export function SortArrow({ sorted }: { sorted: false | "asc" | "desc" }) {
  return sorted === "desc"
    ? <ArrowDown size={12} className="shrink-0" aria-hidden="true" />
    : <ArrowUp size={12} className={cn("shrink-0", !sorted && "opacity-0 group-hover:opacity-40")} aria-hidden="true" />;
}

export function ColumnResizer({ column, width, measure, onChange }: { column: string; width: number | null; measure: () => number; onChange: (width: number | null) => void }) {
  const drag = useRef<{ x: number; width: number; sign: number } | null>(null);
  const sign = (element: Element) => (getComputedStyle(element).direction === "rtl" ? -1 : 1);
  return (
    <span
      role="separator"
      aria-orientation="vertical"
      aria-label={m.data_table_resize_column({ column })}
      aria-valuemin={COLUMN_MIN_WIDTH}
      aria-valuenow={width ?? undefined}
      title={m.chat_resize_composer_hint()}
      tabIndex={0}
      className="absolute inset-y-0 end-0 w-1.5 cursor-col-resize touch-none select-none outline-none hover:bg-resizer-hover focus-visible:bg-resizer-hover"
      onPointerDown={(event) => {
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { x: event.clientX, width: measure(), sign: sign(event.currentTarget) };
      }}
      onPointerMove={(event) => {
        const { current } = drag;
        if (current) onChange(Math.max(COLUMN_MIN_WIDTH, Math.round(current.width + current.sign * (event.clientX - current.x))));
      }}
      onPointerUp={() => { drag.current = null; }}
      onPointerCancel={() => { drag.current = null; }}
      onClick={(event) => event.stopPropagation()}
      onDoubleClick={() => onChange(null)}
      onKeyDown={(event) => {
        if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
        event.preventDefault();
        event.stopPropagation();
        const delta = (event.key === "ArrowRight" ? COLUMN_STEP : -COLUMN_STEP) * sign(event.currentTarget);
        onChange(Math.max(COLUMN_MIN_WIDTH, measure() + delta));
      }}
    />
  );
}

export function useDataTable<T extends RowData>({ name, columns, data, headRowProps }: { name: string; columns: DataHead<T>[]; data: T[]; headRowProps?: ComponentProps<"tr"> }) {
  const [saved, save] = useStored(`orx:table:${name}`, savedLayout);
  const sorting = saved?.sorting ?? [];
  const store = (sizes: Layout["widths"], order: SortingState) => save(sizes || order.length > 0 ? { widths: sizes, sorting: order } : null);
  const resizable = columns.slice(0, -1);
  const widths = saved?.widths && resizable.every((column) => column.id in (saved.widths ?? {})) ? saved.widths : null;
  const headRow = useRef<HTMLTableRowElement>(null);
  const measure = () => widths
    ?? Object.fromEntries(resizable.map((column, index) => [column.id, Math.round(headRow.current?.cells[index]?.getBoundingClientRect().width ?? COLUMN_MIN_WIDTH)]));

  const table = useTable({
    features,
    data,
    columns: columns.map((column): ColumnDef<typeof features, T> => ({
      id: column.id,
      accessorFn: (row) => column.sort?.(row) ?? undefined,
      enableSorting: Boolean(column.sort),
      sortUndefined: "last",
    })),
    sortDescFirst: false,
    state: { sorting },
    onSortingChange: (next) => store(saved?.widths ?? null, typeof next === "function" ? next(sorting) : next),
  });

  return {
    rows: table.getRowModel().rows.map((row) => row.original),
    sorted: sorting.length > 0,
    tableProps: {
      className: widths ? "table-fixed" : undefined,
      style: widths ? { minWidth: resizable.reduce((sum, column) => sum + widths[column.id], COLUMN_MIN_WIDTH * 4) } : undefined,
    },
    colgroup: widths && <colgroup>{resizable.map((column) => <col key={column.id} style={{ width: widths[column.id] }} />)}<col /></colgroup>,
    headRow: (
      <tr {...headRowProps} ref={headRow}>
        {columns.map((column, index) => {
          const sorted = table.getColumn(column.id)?.getIsSorted() ?? false;
          return (
            <th
              key={column.id}
              scope="col"
              aria-sort={sorted === "asc" ? "ascending" : sorted === "desc" ? "descending" : undefined}
              className={cn("relative", column.end ? "text-end" : "text-start", column.className)}
            >
              {column.sort ? (
                <button
                  type="button"
                  title={column.label}
                  className={cn("group inline-flex max-w-full cursor-pointer items-center gap-1 align-bottom hover:text-text focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-focus", column.end && "flex-row-reverse")}
                  onClick={table.getColumn(column.id)?.getToggleSortingHandler()}
                >
                  <span dir="auto" className="min-w-0 truncate">{column.head ?? column.label}</span>
                  {sorted && <SortArrow sorted={sorted} />}
                </button>
              ) : column.head ?? column.label}
              {index < resizable.length && (
                <ColumnResizer
                  column={column.label}
                  width={widths?.[column.id] ?? null}
                  measure={() => measure()[column.id]}
                  onChange={(width) => store(width === null ? null : { ...measure(), [column.id]: width }, sorting)}
                />
              )}
            </th>
          );
        })}
      </tr>
    ),
  };
}

export function DataTable<T extends RowData>({ name, label, columns, data, rowKey, rowProps, className, headClassName, headRowClassName }: {
  name: string;
  label: string;
  columns: DataColumn<T>[];
  data: T[];
  rowKey: (row: T) => Key;
  rowProps?: (row: T) => ComponentProps<"tr">;
  className?: string;
  headClassName?: string;
  headRowClassName?: string;
}) {
  const { rows, tableProps, colgroup, headRow } = useDataTable({ name, columns, data, headRowProps: { className: headRowClassName } });
  return (
    <table aria-label={label} className={cn("w-full border-collapse", tableProps.className, className)} style={tableProps.style}>
      {colgroup}
      <thead className={headClassName}>{headRow}</thead>
      <tbody>
        {rows.map((row) => (
          <tr key={rowKey(row)} {...rowProps?.(row)}>
            {columns.map((column) => <td key={column.id} className={cn(column.end && "text-end", column.cellClassName)}>{column.cell(row)}</td>)}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
