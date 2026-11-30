import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../lib/api';

export const teamKeys = {
  all: ['team'] as const,
  list: (q: string) => ['team', 'list', q] as const,
};

export function useTeam(q = '') {
  return useQuery({
    queryKey: teamKeys.list(q),
    queryFn: async () => (await api.getTeam({ q })).data,
    placeholderData: (previous) => previous,
  });
}

export function useUpdateTeamMember() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, ...input }: { id: string; role?: string; is_active?: boolean }) =>
      api.updateTeamMember(id, input),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: teamKeys.all }),
  });
}
