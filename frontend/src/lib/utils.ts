// Single source of truth for New Zealand formatting.
// Dates: dd/mm/yyyy. Numbers: 1,234.56. Currency: NZD ($1,234.56). Timezone: Pacific/Auckland.

const LOCALE = 'en-NZ';
const TIME_ZONE = 'Pacific/Auckland';
const DASH = '—';

type DateInput = string | number | Date | null | undefined;

function toDate(value: DateInput): Date | null {
  if (value == null || value === '') return null;
  // A bare YYYY-MM-DD is a calendar date: parse it as local, not UTC, so it never shifts a day.
  if (typeof value === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(value)) {
    const [y, m, d] = value.split('-').map(Number);
    return new Date(y, m - 1, d);
  }
  const date = value instanceof Date ? value : new Date(value);
  return Number.isNaN(date.getTime()) ? null : date;
}

/** A YYYY-MM-DD date as local midnight, so the day never shifts. Invalid input gives an Invalid Date. */
export function calendarDate(value: string): Date {
  return toDate(value) ?? new Date(Number.NaN);
}

function isCalendarDate(value: DateInput): boolean {
  return typeof value === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(value);
}

/** dd/mm/yyyy */
export function formatDate(value: DateInput): string {
  const date = toDate(value);
  if (!date) return DASH;
  return new Intl.DateTimeFormat(LOCALE, {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    // Calendar dates were built in local time, so don't convert them again.
    ...(isCalendarDate(value) ? {} : { timeZone: TIME_ZONE }),
  }).format(date);
}

/** dd/mm/yyyy, h:mm am/pm */
export function formatDateTime(value: DateInput): string {
  const date = toDate(value);
  if (!date) return DASH;
  return new Intl.DateTimeFormat(LOCALE, {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    hour12: true,
    timeZone: TIME_ZONE,
  }).format(date);
}

/** h:mm am/pm */
export function formatTime(value: DateInput): string {
  const date = toDate(value);
  if (!date) return DASH;
  return new Intl.DateTimeFormat(LOCALE, {
    hour: 'numeric',
    minute: '2-digit',
    hour12: true,
    timeZone: TIME_ZONE,
  }).format(date);
}

/** Value for an <input type="date"> (always yyyy-mm-dd). */
export function toDateInputValue(value: DateInput): string {
  const date = toDate(value);
  if (!date) return '';
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

/** 1,234.56 */
export function formatNumber(
  value: number | null | undefined,
  decimals = 0,
): string {
  if (value == null || Number.isNaN(value)) return DASH;
  return new Intl.NumberFormat(LOCALE, {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(value);
}

/** $1,234.56 (NZD). Pass decimals: 0 for large totals. */
export function formatCurrency(
  amount: number | null | undefined,
  options: { decimals?: number; currency?: string } | string = {},
): string {
  if (amount == null || Number.isNaN(amount)) return DASH;
  // A bare string is the old (amount, currency) signature.
  const opts = typeof options === 'string' ? { currency: options } : options;
  const decimals = opts.decimals ?? 2;
  return new Intl.NumberFormat(LOCALE, {
    style: 'currency',
    currency: opts.currency ?? 'NZD',
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(amount);
}

/** 12.5% (input is a percentage, not a fraction). */
export function formatPercent(
  value: number | null | undefined,
  decimals = 1,
): string {
  if (value == null || Number.isNaN(value)) return DASH;
  return `${formatNumber(value, decimals)}%`;
}

/** 1,234.5 m³ */
export function formatQuantity(
  value: number | null | undefined,
  unit: string,
  decimals = 2,
): string {
  if (value == null || Number.isNaN(value)) return DASH;
  return `${formatNumber(value, decimals)} ${unit}`;
}

export function cn(...classes: (string | undefined | null | false)[]): string {
  return classes.filter(Boolean).join(' ');
}
