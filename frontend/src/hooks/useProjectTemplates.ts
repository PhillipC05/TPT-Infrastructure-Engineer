import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, type ProjectTemplate } from '../lib/api';

export const templateKeys = {
  all: ['project-templates'] as const,
  list: (q: string, sector: string) => ['project-templates', 'list', q, sector] as const,
};

export function useProjectTemplates(q = '', sector = '') {
  return useQuery({
    queryKey: templateKeys.list(q, sector),
    queryFn: async () => (await api.getProjectTemplates({ q, sector: sector || undefined })).data,
    placeholderData: (previous) => previous,
  });
}

export function useTemplateMutations() {
  const queryClient = useQueryClient();
  const refresh = () => queryClient.invalidateQueries({ queryKey: templateKeys.all });

  const create = useMutation({
    mutationFn: (input: Partial<ProjectTemplate> & { name: string }) => api.createProjectTemplate(input),
    onSuccess: refresh,
  });
  const update = useMutation({
    mutationFn: ({ id, input }: { id: string; input: Partial<ProjectTemplate> }) =>
      api.updateProjectTemplate(id, input),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: (id: string) => api.deleteProjectTemplate(id),
    onSuccess: refresh,
  });
  return { create, update, remove };
}
