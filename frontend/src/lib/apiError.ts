// Reads the message the backend sends with a failed request. The backend answers errors with
// `{ "detail": ... }`, where detail is a string, or for validation errors a list of { msg } items.

interface DetailItem {
  msg?: unknown;
}

function asRecord(value: unknown): Record<string, unknown> | null {
  return value !== null && typeof value === 'object' ? (value as Record<string, unknown>) : null;
}

/** The backend's detail as readable text, or the fallback when there is none. */
export function apiDetail(err: unknown, fallback: string): string {
  const response = asRecord(asRecord(err)?.response);
  const detail = asRecord(response?.data)?.detail;
  if (typeof detail === 'string' && detail.trim()) return detail;
  if (Array.isArray(detail)) {
    const messages = detail
      .map(item => (asRecord(item as DetailItem)?.msg ?? null))
      .filter((msg): msg is string => typeof msg === 'string');
    if (messages.length > 0) return messages.join('; ');
  }
  return fallback;
}
