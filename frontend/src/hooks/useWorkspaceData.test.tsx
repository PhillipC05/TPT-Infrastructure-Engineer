// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { renderHook, waitFor, act } from '@testing-library/react';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '../lib/api';
import { useMarkNotificationRead, useProjectTasks, useStats, useUnreadNotificationCount } from './useWorkspaceData';

vi.mock('../lib/api', () => ({
  api: {
    getStats: vi.fn(),
    getProjectTasks: vi.fn(),
    getNotifications: vi.fn(),
    markNotificationRead: vi.fn(),
    markAllNotificationsRead: vi.fn(),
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

describe('useStats', () => {
  it('returns the server statistics', async () => {
    const stats = {
      total_projects: 3,
      active_projects: 2,
      total_budget: 1000,
      recent_activity_count: 4,
      pending_approvals: 1,
      team_members: 5,
      status_breakdown: { draft: 1, active: 2, completed: 0 },
      cost_breakdown: [],
      trade_breakdown: [],
      project_progress: [],
    };
    mocked.getStats.mockResolvedValue(stats);

    const { result } = renderHook(() => useStats(), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(result.current.data?.active_projects).toBe(2);
  });
});

describe('useProjectTasks', () => {
  it('does not call the API until a project is chosen', () => {
    const { result } = renderHook(() => useProjectTasks(undefined), { wrapper: wrapperFor(freshClient()) });

    expect(result.current.fetchStatus).toBe('idle');
    expect(mocked.getProjectTasks).not.toHaveBeenCalled();
  });

  it('fetches the tasks of the chosen project', async () => {
    mocked.getProjectTasks.mockResolvedValue([]);

    const { result } = renderHook(() => useProjectTasks('project-1'), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(mocked.getProjectTasks).toHaveBeenCalledWith('project-1');
  });
});

describe('useUnreadNotificationCount', () => {
  it('reads the total of unread notifications', async () => {
    mocked.getNotifications.mockResolvedValue({ data: [], total: 7 });

    const { result } = renderHook(() => useUnreadNotificationCount(), { wrapper: wrapperFor(freshClient()) });

    await waitFor(() => expect(result.current.data).toBe(7));
  });
});

describe('useMarkNotificationRead', () => {
  it('refetches the notifications after one is marked read', async () => {
    mocked.getNotifications.mockResolvedValue({ data: [], total: 0 });
    mocked.markNotificationRead.mockResolvedValue(undefined);
    const client = freshClient();
    const { result } = renderHook(
      () => ({ mark: useMarkNotificationRead(), unread: useUnreadNotificationCount() }),
      { wrapper: wrapperFor(client) },
    );
    await waitFor(() => expect(result.current.unread.isSuccess).toBe(true));
    const callsBefore = mocked.getNotifications.mock.calls.length;

    await act(async () => {
      await result.current.mark.mutateAsync(42);
    });

    expect(mocked.markNotificationRead).toHaveBeenCalledWith(42);
    await waitFor(() => expect(mocked.getNotifications.mock.calls.length).toBeGreaterThan(callsBefore));
  });
});
