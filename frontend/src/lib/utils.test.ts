import { describe, expect, it } from 'vitest';
import { calendarDate, formatCurrency, formatDate, formatNumber, formatPercent, formatQuantity, toDateInputValue } from './utils';

describe('formatDate', () => {
  it('shows a calendar date as dd/mm/yyyy without shifting the day', () => {
    expect(formatDate('2026-05-01')).toBe('01/05/2026');
  });

  it('shows a dash for a missing or invalid date', () => {
    expect(formatDate(null)).toBe('—');
    expect(formatDate('')).toBe('—');
    expect(formatDate('not a date')).toBe('—');
  });
});

describe('toDateInputValue', () => {
  it('gives the yyyy-mm-dd value a date input needs', () => {
    expect(toDateInputValue('2026-05-01')).toBe('2026-05-01');
    expect(toDateInputValue(null)).toBe('');
  });
});

describe('formatNumber and formatPercent', () => {
  it('uses thousands separators and the requested decimals', () => {
    expect(formatNumber(1234.5, 2)).toMatch(/1,234\.50/);
    expect(formatNumber(1234.5)).toMatch(/1,235|1,234/);
  });

  it('shows a dash for missing numbers', () => {
    expect(formatNumber(null)).toBe('—');
    expect(formatNumber(Number.NaN)).toBe('—');
  });

  it('treats its input as a percentage, not a fraction', () => {
    expect(formatPercent(12.5)).toMatch(/12\.5%/);
  });
});

describe('formatCurrency', () => {
  it('shows NZD with two decimals by default', () => {
    expect(formatCurrency(1234.5)).toMatch(/\$1,234\.50/);
  });

  it('accepts the old (amount, currency) string form', () => {
    expect(formatCurrency(10, 'AUD')).toMatch(/A?\$10\.00/);
  });

  it('shows a dash for a missing amount', () => {
    expect(formatCurrency(undefined)).toBe('—');
  });
});

describe('formatQuantity', () => {
  it('puts the unit after the number', () => {
    expect(formatQuantity(1234.5, 'm³', 1)).toMatch(/1,234\.5 m³/);
  });
});

describe('calendarDate', () => {
  it('reads a YYYY-MM-DD string as that local day, not the day before in UTC', () => {
    const d = calendarDate('2026-03-08');
    expect(d.getFullYear()).toBe(2026);
    expect(d.getMonth()).toBe(2);
    expect(d.getDate()).toBe(8);
  });
});
