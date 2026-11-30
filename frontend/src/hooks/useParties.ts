import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, type Party, type PartyInput } from '../lib/api';

export type PartyKind = 'clients' | 'suppliers';

export const partyKeys = {
  all: (kind: PartyKind) => [kind] as const,
  list: (kind: PartyKind, q: string, archived: boolean) => [kind, 'list', q, archived] as const,
};

const fetchers = {
  clients: (q: string, archived: boolean) => api.getClients({ q, archived: archived || undefined, limit: 200 }),
  suppliers: (q: string, archived: boolean) => api.getSuppliers({ q, archived: archived || undefined, limit: 200 }),
};

/** Clients or suppliers for the caller's organisation, optionally filtered on the server. */
export function useParties(kind: PartyKind, q = '', archived = false) {
  return useQuery({
    queryKey: partyKeys.list(kind, q, archived),
    queryFn: async () => (await fetchers[kind](q, archived)).data,
    placeholderData: (previous) => previous,
  });
}

/** Create, update and archive for clients or suppliers. Each refreshes the cached lists. */
export function usePartyMutations(kind: PartyKind) {
  const queryClient = useQueryClient();
  const refresh = () => queryClient.invalidateQueries({ queryKey: partyKeys.all(kind) });

  const create = useMutation({
    mutationFn: (input: PartyInput): Promise<Party> =>
      kind === 'clients' ? api.createClient(input) : api.createSupplier(input),
    onSuccess: refresh,
  });
  const update = useMutation({
    mutationFn: ({ id, input }: { id: string; input: PartyInput }): Promise<Party> =>
      kind === 'clients' ? api.updateClient(id, input) : api.updateSupplier(id, input),
    onSuccess: refresh,
  });
  const archive = useMutation({
    mutationFn: (id: string): Promise<void> =>
      kind === 'clients' ? api.deleteClient(id) : api.deleteSupplier(id),
    onSuccess: refresh,
  });
  return { create, update, archive };
}
