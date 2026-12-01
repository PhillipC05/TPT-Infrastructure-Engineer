// Query hooks for the screens that used to load data in effects. Each hook is a TanStack Query, so
// loading and error states come from the query, not from state set inside an effect.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../lib/api';
import type {
  ApiActivity,
  ApiBom,
  ApiEstimateItem,
  ApiNotification,
  ApiPurchaseOrder,
  ApiReading,
  ApiReport,
  ApiReportTemplate,
  ApiSensor,
  ApiStats,
  ApiTask,
  ApiVersion,
  Paged,
} from '../lib/apiTypes';

export const workspaceKeys = {
  stats: ['stats'] as const,
  activity: (limit: number) => ['activity', limit] as const,
  tasks: (projectId: string) => ['tasks', projectId] as const,
  estimates: (projectId: string) => ['estimates', projectId] as const,
  versions: (projectId: string) => ['versions', projectId] as const,
  boms: ['boms'] as const,
  purchaseOrders: ['purchase-orders'] as const,
  notifications: ['notifications'] as const,
  unreadCount: ['notifications', 'unread-count'] as const,
  sensors: ['sensors'] as const,
  readings: (sensorId: string) => ['sensors', sensorId, 'readings'] as const,
  reportTemplates: ['report-templates'] as const,
  reports: ['reports'] as const,
};

export function useStats() {
  return useQuery<ApiStats>({
    queryKey: workspaceKeys.stats,
    queryFn: () => api.getStats(),
  });
}

export function useActivity(limit = 10) {
  return useQuery<ApiActivity[]>({
    queryKey: workspaceKeys.activity(limit),
    queryFn: () => api.getActivityFeed(limit),
  });
}

/** Schedule tasks of one project. Disabled until a project is chosen. */
export function useProjectTasks(projectId: string | undefined) {
  return useQuery<ApiTask[]>({
    queryKey: workspaceKeys.tasks(projectId ?? ''),
    queryFn: () => api.getProjectTasks(projectId!),
    enabled: !!projectId,
  });
}

/** Estimate lines of one project. Disabled until a project is chosen. */
export function useProjectEstimates(projectId: string | undefined) {
  return useQuery<ApiEstimateItem[]>({
    queryKey: workspaceKeys.estimates(projectId ?? ''),
    queryFn: () => api.getProjectEstimates(projectId!),
    enabled: !!projectId,
  });
}

/** Saved versions of one project, newest first. Disabled until a project is chosen. */
export function useProjectVersions(projectId: string | undefined) {
  return useQuery<ApiVersion[]>({
    queryKey: workspaceKeys.versions(projectId ?? ''),
    queryFn: () => api.getProjectVersions(projectId!),
    enabled: !!projectId,
  });
}

export function useBoms() {
  return useQuery<ApiBom[]>({
    queryKey: workspaceKeys.boms,
    queryFn: async () => (await api.getBoms(0, 200)).data,
  });
}

export function usePurchaseOrders() {
  return useQuery<ApiPurchaseOrder[]>({
    queryKey: workspaceKeys.purchaseOrders,
    queryFn: async () => (await api.getPurchaseOrders(0, 200)).data,
  });
}

export function useNotifications(enabled = true) {
  return useQuery<Paged<ApiNotification>>({
    queryKey: workspaceKeys.notifications,
    queryFn: () => api.getNotifications(0, 20),
    enabled,
  });
}

/** The unread count, refreshed every 30 seconds as the notification badge always was. */
export function useUnreadNotificationCount() {
  return useQuery<number>({
    queryKey: workspaceKeys.unreadCount,
    queryFn: async () => (await api.getNotifications(0, 1, true)).total,
    refetchInterval: 30_000,
  });
}

export function useSensors() {
  return useQuery<ApiSensor[]>({
    queryKey: workspaceKeys.sensors,
    queryFn: () => api.getSensors(),
  });
}

export function useSensorReadings(sensorId: string | undefined) {
  return useQuery<ApiReading[]>({
    queryKey: workspaceKeys.readings(sensorId ?? ''),
    queryFn: () => api.getSensorReadings(sensorId!),
    enabled: !!sensorId,
  });
}

/** Generated reports, newest first. */
export function useReports() {
  return useQuery<ApiReport[]>({
    queryKey: workspaceKeys.reports,
    queryFn: async () => (await api.getReports()).data,
  });
}

export function useReportTemplates() {
  return useQuery<ApiReportTemplate[]>({
    queryKey: workspaceKeys.reportTemplates,
    queryFn: () => api.getReportTemplates(),
  });
}

/** Marks every notification read, then refreshes the list and the badge. */
export function useMarkAllNotificationsRead() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => api.markAllNotificationsRead(),
    onSuccess: () => client.invalidateQueries({ queryKey: workspaceKeys.notifications }),
  });
}

/** Marks one notification read, then refreshes the list and the badge. */
export function useMarkNotificationRead() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => api.markNotificationRead(id),
    onSuccess: () => client.invalidateQueries({ queryKey: workspaceKeys.notifications }),
  });
}
