// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '../lib/api';
import { useMaterials } from './useMaterials';
import { useParties } from './useParties';
import { useProjectTemplates } from './useProjectTemplates';
import { useProjects } from './useProjects';
import { useTeam } from './useTeam';

vi.mock('../lib/api', () => ({
  api: {
    getProjects: vi.fn(),
    getMaterials: vi.fn(),
    getClients: vi.fn(),
    getSuppliers: vi.fn(),
    getProjectTemplates: vi.fn(),
    getTeam: vi.fn(),
  },
}));

const mocked = vi.mocked(api);

function wrapperFor(client: QueryClient) {
  return function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}>{children}</QueryClientProvider>;
  };
}

function freshClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false } } });
}

beforeEach(() => {
  vi.resetAllMocks();
});

describe('useProjects', () => {
  it('passes the search term to the API and returns the rows', async () => {
    mocked.getProjects.mockResolvedValue({ data: [{ id: 'p1', name: 'Bridge deck' }], total: 1 } as never);

    const { result } = renderHook(() => useProjects('bridge'), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(mocked.getProjects).toHaveBeenCalledWith(0, 50, 'bridge');
    expect(result.current.data).toEqual([{ id: 'p1', name: 'Bridge deck' }]);
  });

  it('reports a failed request as an error state', async () => {
    mocked.getProjects.mockRejectedValue(new Error('network down'));

    const { result } = renderHook(() => useProjects(), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isError).toBe(true));
  });
});

describe('useMaterials', () => {
  it('requests up to 200 materials with the search term', async () => {
    mocked.getMaterials.mockResolvedValue({ data: [{ id: 'm1', name: 'Concrete C32' }], total: 1 } as never);

    const { result } = renderHook(() => useMaterials('concrete'), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(mocked.getMaterials).toHaveBeenCalledWith(0, 200, 'concrete');
    expect(result.current.data?.[0]?.name).toBe('Concrete C32');
  });
});

describe('useParties', () => {
  it('loads clients for the client kind', async () => {
    mocked.getClients.mockResolvedValue({ data: [{ id: 'c1', name: 'Acme Ltd' }], total: 1 } as never);

    const { result } = renderHook(() => useParties('clients', 'acme'), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(mocked.getClients).toHaveBeenCalled();
    expect(mocked.getSuppliers).not.toHaveBeenCalled();
    expect(result.current.data).toEqual([{ id: 'c1', name: 'Acme Ltd' }]);
  });

  it('loads suppliers for the supplier kind', async () => {
    mocked.getSuppliers.mockResolvedValue({ data: [{ id: 's1', name: 'Hi-Mix' }], total: 1 } as never);

    const { result } = renderHook(() => useParties('suppliers'), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(mocked.getSuppliers).toHaveBeenCalled();
    expect(mocked.getClients).not.toHaveBeenCalled();
  });
});

describe('useProjectTemplates', () => {
  it('sends the sector only when one is chosen', async () => {
    mocked.getProjectTemplates.mockResolvedValue({ data: [], total: 0 } as never);

    const { result } = renderHook(() => useProjectTemplates('', ''), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(mocked.getProjectTemplates).toHaveBeenCalledWith({ q: '', sector: undefined });
  });

  it('sends the chosen sector', async () => {
    mocked.getProjectTemplates.mockResolvedValue({ data: [], total: 0 } as never);

    const { result } = renderHook(() => useProjectTemplates('', 'roads'), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(mocked.getProjectTemplates).toHaveBeenCalledWith({ q: '', sector: 'roads' });
  });
});

describe('useTeam', () => {
  it('searches the team by the query', async () => {
    mocked.getTeam.mockResolvedValue({ data: [{ id: 'u1', first_name: 'Ana' }], total: 1 } as never);

    const { result } = renderHook(() => useTeam('ana'), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(mocked.getTeam).toHaveBeenCalledWith({ q: 'ana' });
  });
});
