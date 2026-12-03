import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import { api } from '../lib/api';
import { formatCurrency, formatDate, formatDateTime, formatNumber } from '../lib/utils';
import { toast } from '../lib/toast';
import { apiDetail } from '../lib/apiError';
import { useProjectPresence } from '../hooks/useProjectPresence';

type Tab = 'overview' | 'comments' | 'files' | 'history';
const TABS: { id: Tab; label: string }[] = [
  { id: 'overview', label: 'Overview' },
  { id: 'comments', label: 'Comments' },
  { id: 'files', label: 'Files' },
  { id: 'history', label: 'History' },
];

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
  const queryClient = useQueryClient();
  const [tab, setTab] = useState<Tab>('overview');
  const viewers = useProjectPresence(projectId || undefined, (msg) => {
    if (msg.type === 'comment_created') void queryClient.invalidateQueries({ queryKey: ['comments', projectId] });
    if (msg.type === 'file_uploaded') void queryClient.invalidateQueries({ queryKey: ['attachments', projectId] });
  });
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

      <nav aria-label="Project sections" className="flex gap-2 border-b border-gray-200">
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            onClick={() => setTab(t.id)}
            aria-current={tab === t.id ? 'page' : undefined}
            className={`px-3 py-2 text-sm font-medium border-b-2 -mb-px ${tab === t.id ? 'border-blue-600 text-blue-700' : 'border-transparent text-gray-500 hover:text-gray-700'}`}
          >
            {t.label}
          </button>
        ))}
      </nav>

      {tab === 'overview' && (<>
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
          {carbon.designs.length > 1 && (
            <div className="bg-white border border-gray-200 rounded-lg overflow-x-auto">
              <p className="px-4 py-2 font-medium text-gray-900 border-b border-gray-100">
                Compare options across designs (lowest carbon first)
              </p>
              <table className="w-full text-sm">
                <thead className="bg-gray-50 text-gray-600">
                  <tr>
                    <th scope="col" className="px-4 py-2 text-left">Design</th>
                    <th scope="col" className="px-4 py-2 text-left">Option</th>
                    <th scope="col" className="px-4 py-2 text-right">Cost</th>
                    <th scope="col" className="px-4 py-2 text-right">Carbon (kg CO₂e)</th>
                    <th scope="col" className="px-4 py-2 text-left">Compliance</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-gray-100">
                  {carbon.designs
                    .flatMap((d) => d.alternatives.map((a) => ({ design: d.name, alt: a })))
                    .filter((row) => row.alt.carbon_kg != null)
                    .sort((x, y) => (x.alt.carbon_kg ?? 0) - (y.alt.carbon_kg ?? 0))
                    .map((row) => (
                      <tr key={row.alt.id} className={row.alt.compliance_status === 'fail' ? 'text-red-700' : row.alt.is_selected ? 'bg-blue-50' : ''}>
                        <td className="px-4 py-2">{row.design}</td>
                        <td className="px-4 py-2">{row.alt.name}{row.alt.is_selected ? ' (chosen)' : ''}</td>
                        <td className="px-4 py-2 text-right">{row.alt.cost_estimate == null ? '—' : formatCurrency(row.alt.cost_estimate)}</td>
                        <td className="px-4 py-2 text-right">{formatNumber(row.alt.carbon_kg ?? 0)}</td>
                        <td className="px-4 py-2">{row.alt.compliance_status === 'fail' ? 'Fails its check' : row.alt.compliance_status ?? '—'}</td>
                      </tr>
                    ))}
                </tbody>
              </table>
            </div>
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
      </>)}
      {tab === 'comments' && <CommentsTab projectId={projectId} />}
      {tab === 'files' && <FilesTab projectId={projectId} />}
      {tab === 'history' && <HistoryTab projectId={projectId} />}
    </div>
  );
}

function CommentsTab({ projectId }: { projectId: string }) {
  const queryClient = useQueryClient();
  const [text, setText] = useState('');
  const [error, setError] = useState<string | null>(null);
  const query = useQuery({ queryKey: ['comments', projectId], queryFn: () => api.getProjectComments(projectId) });

  async function post(e: React.FormEvent) {
    e.preventDefault();
    if (!text.trim()) return;
    try {
      await api.createProjectComment(projectId, text.trim());
      setText('');
      setError(null);
      await queryClient.invalidateQueries({ queryKey: ['comments', projectId] });
    } catch (err) {
      setError(apiDetail(err, 'The comment could not be posted.'));
    }
  }

  return (
    <section aria-labelledby="comments-heading" className="space-y-4">
      <h2 id="comments-heading" className="text-lg font-semibold text-gray-900">Comments</h2>
      <form onSubmit={post} className="space-y-2">
        <label htmlFor="comment-text" className="sr-only">Write a comment</label>
        <textarea
          id="comment-text"
          value={text}
          onChange={(e) => setText(e.target.value)}
          rows={3}
          className="w-full border border-gray-300 rounded-md px-3 py-2 text-sm"
          placeholder="Write a comment. Use @[Name](user-id) to mention someone."
        />
        {error && <p className="text-sm text-red-700">{error}</p>}
        <button type="submit" disabled={!text.trim()} className="px-4 py-2 bg-blue-600 text-white rounded-md text-sm disabled:opacity-50">
          Post comment
        </button>
      </form>
      {query.isPending ? (
        <p className="text-gray-500">Loading comments…</p>
      ) : (query.data ?? []).length === 0 ? (
        <p className="text-gray-500">No comments yet.</p>
      ) : (
        <ul className="space-y-3">
          {(query.data ?? []).map((c) => (
            <li key={c.id} className="bg-white border border-gray-200 rounded-lg p-3">
              <p className="text-sm text-gray-900 whitespace-pre-wrap">{c.content}</p>
              <p className="text-xs text-gray-500 mt-1">
                {formatDateTime(c.created_at)}{c.is_edited ? ' · edited' : ''}
              </p>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function FilesTab({ projectId }: { projectId: string }) {
  const queryClient = useQueryClient();
  const [error, setError] = useState<string | null>(null);
  const query = useQuery({ queryKey: ['attachments', projectId], queryFn: () => api.getProjectAttachments(projectId) });

  async function upload(file: File | undefined) {
    if (!file) return;
    try {
      await api.uploadProjectAttachment(projectId, file);
      setError(null);
      await queryClient.invalidateQueries({ queryKey: ['attachments', projectId] });
    } catch (err) {
      setError(apiDetail(err, 'The file could not be uploaded.'));
    }
  }

  return (
    <section aria-labelledby="files-heading" className="space-y-4">
      <div className="flex justify-between items-center">
        <h2 id="files-heading" className="text-lg font-semibold text-gray-900">Files</h2>
        <label className="px-4 py-2 border border-gray-300 rounded-md text-sm cursor-pointer hover:bg-gray-50">
          Upload file
          <input type="file" className="sr-only" onChange={(e) => { void upload(e.target.files?.[0]); e.target.value = ''; }} />
        </label>
      </div>
      {error && <p className="text-sm text-red-700">{error}</p>}
      {query.isPending ? (
        <p className="text-gray-500">Loading files…</p>
      ) : (query.data ?? []).length === 0 ? (
        <p className="text-gray-500">No files yet. Uploads are checked for type and content before they are stored.</p>
      ) : (
        <ul className="divide-y divide-gray-100 bg-white border border-gray-200 rounded-lg">
          {(query.data ?? []).map((f) => (
            <li key={f.id} className="px-4 py-3 flex justify-between gap-4 text-sm">
              <span className="text-gray-900">{f.original_filename}</span>
              <span className="text-gray-500">{Math.round(f.file_size / 1024)} KB · {formatDate(f.created_at)}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function HistoryTab({ projectId }: { projectId: string }) {
  const query = useQuery({ queryKey: ['versions', projectId], queryFn: () => api.getProjectVersions(projectId) });
  return (
    <section aria-labelledby="history-heading" className="space-y-4">
      <h2 id="history-heading" className="text-lg font-semibold text-gray-900">History</h2>
      {query.isPending ? (
        <p className="text-gray-500">Loading history…</p>
      ) : (query.data ?? []).length === 0 ? (
        <p className="text-gray-500">No saved versions yet.</p>
      ) : (
        <ol className="space-y-2">
          {[...(query.data ?? [])].sort((a, b) => b.version_number - a.version_number).map((v) => (
            <li key={v.id} className="bg-white border border-gray-200 rounded-lg p-3 text-sm">
              <span className="font-medium text-gray-900">Version {v.version_number}</span>
              <span className="text-gray-500"> · {formatDateTime(v.created_at)}</span>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

