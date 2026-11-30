import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { cn } from '../../lib/utils';

export interface ComboboxOption {
  value: string;
  label: string;
  /** Secondary text shown under the label (for example a project number). */
  description?: string;
}

export interface ComboboxProps {
  /** The selected option's value, or '' for none. */
  value: string;
  onChange: (value: string, option: ComboboxOption | null) => void;
  /** Options to show. When `onSearch` is set these are the server results. */
  options: ComboboxOption[];
  /** Called (debounced) with the typed text, so the parent can fetch matches from the server. */
  onSearch?: (query: string) => void;
  /** Label of the selected value, for when it is not in `options` (for example before the first fetch). */
  selectedLabel?: string;
  label?: string;
  /** Keep the label for screen readers but do not show it (for pickers in a toolbar). */
  hideLabel?: boolean;
  placeholder?: string;
  disabled?: boolean;
  loading?: boolean;
  error?: string;
  helperText?: string;
  /** Shows a "+ Create new" row at the bottom of the list. */
  onCreate?: (query: string) => void;
  createLabel?: string;
  /** Allow clearing back to no selection. */
  clearable?: boolean;
  id?: string;
  className?: string;
}

const SEARCH_DEBOUNCE_MS = 250;

export function Combobox({
  value,
  onChange,
  options,
  onSearch,
  selectedLabel,
  label,
  hideLabel,
  placeholder = 'Search…',
  disabled,
  loading,
  error,
  helperText,
  onCreate,
  createLabel = 'Create new',
  clearable = true,
  id,
  className,
}: ComboboxProps) {
  const autoId = useId();
  const inputId = id ?? `combobox-${autoId}`;
  const listId = `${inputId}-list`;

  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const rootRef = useRef<HTMLDivElement>(null);

  const selected = options.find((o) => o.value === value);
  const shownLabel = selected?.label ?? selectedLabel ?? '';

  // Server-backed search is debounced. Without onSearch the list is filtered here.
  useEffect(() => {
    if (!onSearch || !open) return;
    const timer = setTimeout(() => onSearch(query), SEARCH_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [query, open, onSearch]);

  const visible = useMemo(() => {
    if (onSearch) return options;
    const q = query.trim().toLowerCase();
    if (!q) return options;
    return options.filter(
      (o) => o.label.toLowerCase().includes(q) || o.description?.toLowerCase().includes(q),
    );
  }, [options, query, onSearch]);

  const showCreate = !!onCreate;
  const rowCount = visible.length + (showCreate ? 1 : 0);
  // Keep the highlighted row valid when the list shrinks while typing.
  const activeRow = Math.min(active, Math.max(rowCount - 1, 0));

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) close();
    };
    document.addEventListener('mousedown', onDown);
    return () => document.removeEventListener('mousedown', onDown);
  }, [open]);

  function close() {
    setOpen(false);
    setQuery('');
  }

  function choose(option: ComboboxOption) {
    onChange(option.value, option);
    close();
  }

  function create() {
    onCreate?.(query.trim());
    close();
  }

  function onKeyDown(e: React.KeyboardEvent) {
    if (disabled) return;
    switch (e.key) {
      case 'ArrowDown':
        e.preventDefault();
        if (!open) setOpen(true);
        else setActive(Math.min(activeRow + 1, Math.max(rowCount - 1, 0)));
        break;
      case 'ArrowUp':
        e.preventDefault();
        setActive(Math.max(activeRow - 1, 0));
        break;
      case 'Enter':
        if (!open) return;
        e.preventDefault();
        if (activeRow < visible.length) choose(visible[activeRow]);
        else if (showCreate) create();
        break;
      case 'Escape':
        if (open) {
          e.preventDefault();
          close();
        }
        break;
      case 'Tab':
        if (open) close();
        break;
    }
  }

  return (
    <div className={cn('w-full relative', className)} ref={rootRef}>
      {label && (
        <label
          htmlFor={inputId}
          className={cn('block text-sm font-medium text-gray-700 mb-1', hideLabel && 'sr-only')}
        >
          {label}
        </label>
      )}
      <div className="relative">
        <input
          id={inputId}
          type="text"
          role="combobox"
          aria-expanded={open}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={open ? `${inputId}-opt-${activeRow}` : undefined}
          aria-invalid={!!error}
          autoComplete="off"
          disabled={disabled}
          placeholder={open ? 'Type to search…' : placeholder}
          value={open ? query : shownLabel}
          onChange={(e) => {
            setQuery(e.target.value);
            setActive(0);
            if (!open) setOpen(true);
          }}
          onFocus={() => !disabled && setOpen(true)}
          onKeyDown={onKeyDown}
          className={cn(
            'w-full px-3 py-2 pr-16 border rounded-md text-sm transition-all',
            'focus:outline-none focus:ring-2 focus:ring-offset-0',
            error
              ? 'border-red-500 focus:ring-red-500 focus:border-red-500'
              : 'border-gray-300 focus:ring-blue-500 focus:border-blue-500',
            disabled ? 'bg-gray-100 cursor-not-allowed opacity-50' : 'bg-white',
          )}
        />
        <div className="absolute inset-y-0 right-0 flex items-center gap-1 pr-2">
          {clearable && value && !disabled && (
            <button
              type="button"
              aria-label="Clear selection"
              onClick={() => {
                onChange('', null);
                close();
              }}
              className="text-gray-400 hover:text-gray-600 px-1"
            >
              ×
            </button>
          )}
          <span aria-hidden="true" className="text-gray-400 text-xs">
            ▾
          </span>
        </div>
      </div>

      {open && (
        <ul
          id={listId}
          role="listbox"
          className="absolute z-30 mt-1 w-full max-h-60 overflow-auto bg-white border border-gray-200 rounded-md shadow-lg text-sm"
        >
          {loading && <li className="px-3 py-2 text-gray-500">Loading…</li>}
          {!loading && visible.length === 0 && (
            <li className="px-3 py-2 text-gray-500">No matches</li>
          )}
          {visible.map((o, i) => (
            <li
              key={o.value}
              id={`${inputId}-opt-${i}`}
              role="option"
              aria-selected={o.value === value}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => choose(o)}
              onMouseEnter={() => setActive(i)}
              className={cn(
                'px-3 py-2 cursor-pointer',
                i === activeRow ? 'bg-blue-50' : '',
                o.value === value ? 'font-medium' : '',
              )}
            >
              <div>{o.label}</div>
              {o.description && <div className="text-xs text-gray-500">{o.description}</div>}
            </li>
          ))}
          {showCreate && (
            <li
              id={`${inputId}-opt-${visible.length}`}
              role="option"
              aria-selected={false}
              onMouseDown={(e) => e.preventDefault()}
              onClick={create}
              onMouseEnter={() => setActive(visible.length)}
              className={cn(
                'px-3 py-2 cursor-pointer border-t border-gray-100 text-blue-700',
                activeRow === visible.length ? 'bg-blue-50' : '',
              )}
            >
              + {createLabel}
              {query.trim() ? ` “${query.trim()}”` : ''}
            </li>
          )}
        </ul>
      )}

      {(error || helperText) && (
        <p className={cn('mt-1 text-xs', error ? 'text-red-600' : 'text-gray-500')}>
          {error || helperText}
        </p>
      )}
    </div>
  );
}
