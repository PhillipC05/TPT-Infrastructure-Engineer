import { useEffect, useRef, type ReactNode } from 'react';
import { cn } from '../../lib/utils';

export interface Column<T> {
  key: string;
  header: string;
  render: (row: T) => ReactNode;
  align?: 'left' | 'right';
  className?: string;
}

interface Props<T> {
  columns: Column<T>[];
  rows: T[];
  rowKey: (row: T) => string;
  loading?: boolean;
  emptyText?: string;
  /** Rendered at the right of each row, for Edit / Archive buttons. */
  actions?: (row: T) => ReactNode;
  /** Adds a checkbox column. Pass selected and onSelectedChange together. */
  selected?: Set<string>;
  onSelectedChange?: (next: Set<string>) => void;
}

export function DataTable<T>({
  columns,
  rows,
  rowKey,
  loading,
  emptyText = 'Nothing here yet.',
  actions,
  selected,
  onSelectedChange,
}: Props<T>) {
  const selectable = !!selected && !!onSelectedChange;
  const keys = rows.map(rowKey);
  const selectedHere = selectable ? keys.filter((k) => selected!.has(k)).length : 0;
  const allSelected = selectable && keys.length > 0 && selectedHere === keys.length;
  const someSelected = selectable && selectedHere > 0 && !allSelected;
  const selectAllRef = useRef<HTMLInputElement>(null);

  // A checkbox cannot show "some selected" through its props, so set it directly.
  useEffect(() => {
    if (selectAllRef.current) selectAllRef.current.indeterminate = someSelected;
  }, [someSelected]);

  function toggleAll() {
    if (!selectable) return;
    const next = new Set(selected);
    if (allSelected) keys.forEach((k) => next.delete(k));
    else keys.forEach((k) => next.add(k));
    onSelectedChange!(next);
  }

  function toggleOne(key: string) {
    if (!selectable) return;
    const next = new Set(selected);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    onSelectedChange!(next);
  }

  const extraColumns = (actions ? 1 : 0) + (selectable ? 1 : 0);
  const span = columns.length + extraColumns;

  return (
    <div className="bg-white border border-gray-200 rounded-lg overflow-x-auto">
      <table className="w-full text-sm">
        <thead className="bg-gray-50 text-gray-600">
          <tr>
            {selectable && (
              <th scope="col" className="px-4 py-3 w-10">
                <input
                  ref={selectAllRef}
                  type="checkbox"
                  aria-label="Select all rows on this page"
                  checked={allSelected}
                  disabled={keys.length === 0}
                  onChange={toggleAll}
                  className="w-4 h-4 rounded"
                />
              </th>
            )}
            {columns.map((c) => (
              <th
                key={c.key}
                scope="col"
                className={cn('px-4 py-3 font-medium', c.align === 'right' ? 'text-right' : 'text-left', c.className)}
              >
                {c.header}
              </th>
            ))}
            {actions && <th scope="col" className="px-4 py-3"><span className="sr-only">Actions</span></th>}
          </tr>
        </thead>
        <tbody className="divide-y divide-gray-100">
          {loading && rows.length === 0 && (
            <tr>
              <td colSpan={span} className="px-4 py-8 text-center text-gray-500">
                Loading…
              </td>
            </tr>
          )}
          {!loading && rows.length === 0 && (
            <tr>
              <td colSpan={span} className="px-4 py-8 text-center text-gray-500">
                {emptyText}
              </td>
            </tr>
          )}
          {rows.map((row) => {
            const key = rowKey(row);
            return (
              <tr key={key} className={cn('hover:bg-gray-50', selectable && selected!.has(key) && 'bg-blue-50')}>
                {selectable && (
                  <td className="px-4 py-3">
                    <input
                      type="checkbox"
                      aria-label="Select this row"
                      checked={selected!.has(key)}
                      onChange={() => toggleOne(key)}
                      className="w-4 h-4 rounded"
                    />
                  </td>
                )}
                {columns.map((c) => (
                  <td
                    key={c.key}
                    className={cn('px-4 py-3', c.align === 'right' ? 'text-right' : 'text-left', c.className)}
                  >
                    {c.render(row)}
                  </td>
                ))}
                {actions && <td className="px-4 py-3 text-right whitespace-nowrap space-x-2">{actions(row)}</td>}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
