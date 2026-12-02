import { useQuery } from '@tanstack/react-query';
import { Link, useParams } from 'react-router-dom';
import { api } from '../lib/api';
import { formatCurrency, formatDate } from '../lib/utils';
import { useProjectPresence } from '../hooks/useProjectPresence';

const SECTIONS: { label: string; to: (id: string) => string; note: string }[] = [
  { label: 'Schedule', to: () => '/schedule', note: 'Tasks and Gantt chart' },
  { label: 'Estimate', to: () => '/estimator', note: 'Cost estimate items' },
  { label: 'Designs', to: (id) => `/designs?project=${id}`, note: 'Generated designs' },
  { label: 'Drawings', to: (id) => `/drawings?project=${id}`, note: 'Sections and plans' },
  { label: 'Procurement', to: () => '/procurement', note: 'Purchase orders and BOMs' },
  { label: 'Reports', to: () => '/reports', note: 'Feasibility and cost reports' },
];

/** One project: its details, who is viewing it now, and links to the screens that hold its data. */
export default function ProjectWorkspacePage() {
  const { projectId = '' } = useParams();
  const projectQuery = useQuery({
    queryKey: ['project', projectId],
    queryFn: () => api.getProject(projectId),
    enabled: !!projectId,
  });
  const viewers = useProjectPresence(projectId || undefined);
  const project = projectQuery.data;

  if (projectQuery.isPending) {
    return <p className="text-gray-500">Loading project…</p>;
  }
  if (projectQuery.isError || !project) {
    return (
      <div className="space-y-3">
        <p className="text-red-700">This project could not be opened.</p>
        <Link to="/projects" className="text-blue-600 underline">Back to projects</Link>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap justify-between gap-4 items-start">
        <div>
          <Link to="/projects" className="text-sm text-blue-600 underline">All projects</Link>
          <h1 className="text-2xl font-bold text-gray-900 mt-1">{project.name}</h1>
          <p className="text-gray-500 mt-1">
            {project.project_number ? `${project.project_number} · ` : ''}
            {project.client_name ?? 'No client'} · {project.status}
          </p>
        </div>
        <div className="text-sm text-gray-600 text-right" aria-live="polite">
          <p className="font-medium text-gray-900">Viewing now</p>
          {viewers.length === 0 ? (
            <p>Only you</p>
          ) : (
            <ul className="mt-1 space-y-1">
              {viewers.map((u) => (
                <li key={u.user_id}>{u.name}</li>
              ))}
            </ul>
          )}
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="bg-white border border-gray-200 rounded-lg p-4">
          <p className="text-sm text-gray-500">Budget</p>
          <p className="text-xl font-semibold text-gray-900">{project.budget == null ? '—' : formatCurrency(project.budget)}</p>
        </div>
        <div className="bg-white border border-gray-200 rounded-lg p-4">
          <p className="text-sm text-gray-500">Start</p>
          <p className="text-xl font-semibold text-gray-900">{formatDate(project.start_date)}</p>
        </div>
        <div className="bg-white border border-gray-200 rounded-lg p-4">
          <p className="text-sm text-gray-500">End</p>
          <p className="text-xl font-semibold text-gray-900">{formatDate(project.end_date)}</p>
        </div>
      </div>

      <div>
        <h2 className="text-lg font-semibold text-gray-900 mb-3">Project data</h2>
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
          {SECTIONS.map((s) => (
            <Link key={s.label} to={s.to(project.id)} className="block bg-white border border-gray-200 rounded-lg p-4 hover:bg-gray-50">
              <p className="font-medium text-gray-900">{s.label}</p>
              <p className="text-sm text-gray-500">{s.note}</p>
            </Link>
          ))}
        </div>
      </div>
    </div>
  );
}
