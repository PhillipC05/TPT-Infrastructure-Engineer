import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useMemo } from 'react';
import { api } from '../lib/api';
import type { ComboboxOption } from '../components/ui';

export const projectKeys = {
  all: ['projects'] as const,
  list: (q: string) => ['projects', 'list', q] as const,
};

/** Projects, optionally filtered server-side by a search string. */
export function useProjects(q = '') {
  return useQuery({
    queryKey: projectKeys.list(q),
    queryFn: async () => (await api.getProjects(0, 50, q)).data,
    placeholderData: (previous) => previous,
  });
}

export function useInvalidateProjects() {
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: projectKeys.all });
}

export function projectOption(p: { id: string; name: string; project_number?: string | null }): ComboboxOption {
  return { value: p.id, label: p.name, description: p.project_number ?? undefined };
}

/** Options for a project Combobox. Pass the typed text to search on the server. */
export function useProjectOptions(q: string) {
  const query = useProjects(q);
  const options = useMemo(() => (query.data ?? []).map(projectOption), [query.data]);
  return { options, loading: query.isFetching };
}
