import { describe, expect, it } from 'vitest';
import { toCsv, type CsvColumn } from './csv';

type Row = { name: string; cost: number | null };

const columns: CsvColumn<Row>[] = [
  { header: 'Name', value: (r) => r.name },
  { header: 'Cost', value: (r) => r.cost },
];

describe('toCsv', () => {
  it('writes a header and one line per row with CRLF endings', () => {
    expect(toCsv([{ name: 'Concrete', cost: 345 }], columns)).toBe('Name,Cost\r\nConcrete,345\r\n');
  });

  it('quotes cells with commas, quotes and line breaks', () => {
    const csv = toCsv([{ name: 'Gravel, 20mm "crushed"\nsite', cost: null }], columns);
    expect(csv).toBe('Name,Cost\r\n"Gravel, 20mm ""crushed""\nsite",\r\n');
  });

  it('neutralises cells that spreadsheets would read as formulas', () => {
    const csv = toCsv([{ name: '=HYPERLINK("x")', cost: 1 }, { name: '+1', cost: 2 }], columns);
    expect(csv).toContain("'=HYPERLINK");
    expect(csv).toContain("'+1");
  });

  it('writes an empty file body for no rows', () => {
    expect(toCsv([], columns)).toBe('Name,Cost\r\n');
  });
});
