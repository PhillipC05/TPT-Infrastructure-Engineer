import { useQuery } from '@tanstack/react-query';
import { Link, useParams } from 'react-router-dom';
import { api } from '../lib/api';
import { formatCurrency, formatDate, formatNumber } from '../lib/utils';
import { toast } from '../lib/toast';
import { apiDetail } from '../lib/apiError';
import { useQueryClient } from '@tanstack/react-query';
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
  const queryClient = useQueryClient();
  const carbonQuery = useQuery({
    queryKey: ['carbon-cost', projectId],
    queryFn: () => api.getProjectCarbonCost(projectId),
    enabled: !!projectId,
  });
  const carbon = carbonQuery.data;

  async function choose(designId: string, alternativeId: string) {
    try {
      await api.selectAlternative(projectId, designId, alternativeId);
      await queryClient.invalidateQueries({ queryKey: ['carbon-cost', projectId] });
    } catch (e) {
      toast.error(apiDetail(e, 'Could not choose that option.'));
    }
  }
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

      {carbon && (
        <section aria-labelledby="carbon-heading" className="space-y-4">
          <h2 id="carbon-heading" className="text-lg font-semibold text-gray-900">Carbon and cost</h2>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div className="bg-white border border-gray-200 rounded-lg p-4">
              <p className="text-sm text-gray-500">Estimate total</p>
              <p className="text-xl font-semibold text-gray-900">{formatCurrency(carbon.estimate.total)}</p>
            </div>
            <div className="bg-white border border-gray-200 rounded-lg p-4">
              <p className="text-sm text-gray-500">Chosen designs cost</p>
              <p className="text-xl font-semibold text-gray-900">{formatCurrency(carbon.selected.cost_estimate)}</p>
            </div>
            <div className="bg-white border border-gray-200 rounded-lg p-4">
              <p className="text-sm text-gray-500">Chosen designs carbon</p>
              <p className="text-xl font-semibold text-gray-900">{formatNumber(carbon.selected.carbon_kg)} kg CO₂e</p>
            </div>
          </div>
          {carbon.hints.length > 0 && (
            <ul className="bg-amber-50 border border-amber-200 rounded-lg p-4 text-sm text-amber-900 space-y-1 list-disc list-inside">
              {carbon.hints.map((h) => (
                <li key={h}>{h}</li>
              ))}
            </ul>
          )}
          {carbon.designs.length === 0 ? (
            <p className="text-sm text-gray-500">No designs yet. Generate a design to compare its options here.</p>
          ) : (
            carbon.designs.map((d) => (
              <div key={d.id} className="bg-white border border-gray-200 rounded-lg overflow-x-auto">
                <p className="px-4 py-2 font-medium text-gray-900 border-b border-gray-100">{d.name}</p>
                <table className="w-full text-sm">
                  <thead className="bg-gray-50 text-gray-600">
                    <tr>
                      <th scope="col" className="px-4 py-2 text-left">Option</th>
                      <th scope="col" className="px-4 py-2 text-right">Cost</th>
                      <th scope="col" className="px-4 py-2 text-right">Carbon (kg CO₂e)</th>
                      <th scope="col" className="px-4 py-2 text-left">Compliance</th>
                      <th scope="col" className="px-4 py-2"><span className="sr-only">Choose</span></th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-gray-100">
                    {d.alternatives.map((a) => (
                      <tr key={a.id} className={a.is_selected ? 'bg-blue-50' : ''}>
                        <td className="px-4 py-2">{a.name}{a.variant ? ` (${a.variant})` : ''}</td>
                        <td className="px-4 py-2 text-right">{a.cost_estimate == null ? '—' : formatCurrency(a.cost_estimate)}</td>
                        <td className="px-4 py-2 text-right">{a.carbon_kg == null ? '—' : formatNumber(a.carbon_kg)}</td>
                        <td className="px-4 py-2">{a.compliance_status ?? '—'}</td>
                        <td className="px-4 py-2 text-right">
                          {a.is_selected ? (
                            <span className="text-blue-700 font-medium">Chosen</span>
                          ) : (
                            <button
                              type="button"
                              onClick={() => void choose(d.id, a.id)}
                              className="text-blue-600 underline"
                            >
                              Choose
                            </button>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))
          )}
        </section>
      )}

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
