import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useMemo } from 'react';
import { api } from '../lib/api';
import type { ComboboxOption } from '../components/ui';

export const materialKeys = {
  all: ['materials'] as const,
  list: (q: string) => ['materials', 'list', q] as const,
};

export function useMaterials(q = '') {
  return useQuery({
    queryKey: materialKeys.list(q),
    queryFn: async () => (await api.getMaterials(0, 200, q)).data,
    placeholderData: (previous) => previous,
  });
}

export function useInvalidateMaterials() {
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: materialKeys.all });
}

export function useMaterialOptions(q: string) {
  const query = useMaterials(q);
  const options = useMemo<ComboboxOption[]>(
    () =>
      (query.data ?? []).map((m: { id: string; name: string; category?: string | null }) => ({
        value: m.id,
        label: m.name,
        description: m.category ?? undefined,
      })),
    [query.data],
  );
  return { options, loading: query.isFetching };
}
