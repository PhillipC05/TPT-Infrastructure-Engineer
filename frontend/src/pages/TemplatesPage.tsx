import { useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Button, Input, Modal, useConfirm } from '../components/ui';
import { TemplateEditor } from '../components/masterdata/TemplateEditor';
import { useProjectTemplates, useTemplateMutations } from '../hooks/useProjectTemplates';
import type { ProjectTemplate } from '../lib/api';
import { useCanWrite } from '../lib/permissions';
import { formatCurrency, formatNumber } from '../lib/utils';

function errorText(e: unknown, fallback: string): string {
  const detail = (e as { response?: { data?: { detail?: unknown } } })?.response?.data?.detail;
  if (typeof detail === 'string') return detail;
  if (Array.isArray(detail) && detail[0]?.msg) return String(detail[0].msg);
  return fallback;
}

export default function TemplatesPage() {
  const canEdit = useCanWrite();
  const { confirm, confirmDialog } = useConfirm();
  const navigate = useNavigate();
  const [search, setSearch] = useState('');
  const [sector, setSector] = useState('');
  const query = useProjectTemplates(search, sector);
  const all = useProjectTemplates('', '');
  const { create, remove } = useTemplateMutations();

  const [viewing, setViewing] = useState<ProjectTemplate | null>(null);
  const [editing, setEditing] = useState<ProjectTemplate | 'new' | null>(null);
  const [error, setError] = useState<string | null>(null);

  const sectors = useMemo(
    () => Array.from(new Set((all.data ?? []).map((t) => t.sector))).sort(),
    [all.data],
  );

  const grouped = useMemo(() => {
    const groups = new Map<string, ProjectTemplate[]>();
    for (const t of query.data ?? []) {
      groups.set(t.sector, [...(groups.get(t.sector) ?? []), t]);
    }
    return Array.from(groups.entries()).sort(([a], [b]) => a.localeCompare(b));
  }, [query.data]);

  async function copyToMine(t: ProjectTemplate) {
    setError(null);
    try {
      const copy = await create.mutateAsync({
        name: `${t.name} (copy)`,
        sector: t.sector,
        category: t.category,
        description: t.description,
        design_template: t.design_template,
        payload: t.payload,
      });
      setViewing(null);
      setEditing(copy);
    } catch (e) {
      setError(errorText(e, 'Could not copy the template.'));
    }
  }

  return (
    <div className="space-y-6">
    {confirmDialog}
      <div className="flex flex-col sm:flex-row justify-between items-start sm:items-center gap-4">
        <div>
          <h1 className="text-2xl font-bold text-gray-900">Project templates</h1>
          <p className="text-gray-500 mt-1">
            Starting points for new projects: a task list and estimate lines you edit afterwards. Rates in the
            built-in templates are indicative placeholders, not quotes.
          </p>
        </div>
        {canEdit && <Button variant="primary" onClick={() => setEditing('new')}>New template</Button>}
      </div>

      <div className="flex flex-col sm:flex-row gap-4">
        <Input
          placeholder="Search templates…"
          aria-label="Search templates"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="flex-1"
        />
        <select
          aria-label="Filter by sector"
          value={sector}
          onChange={(e) => setSector(e.target.value)}
          className="border border-gray-300 rounded-md px-3 py-2 text-sm bg-white"
        >
          <option value="">All sectors</option>
          {sectors.map((s) => (
            <option key={s} value={s}>{s}</option>
          ))}
        </select>
      </div>

      {error && <div className="bg-red-50 border border-red-200 text-red-700 px-4 py-3 rounded-md text-sm">{error}</div>}

      {query.isLoading && <p className="text-gray-500">Loading…</p>}
      {!query.isLoading && grouped.length === 0 && (
        <p className="text-gray-500">No templates match.</p>
      )}

      {grouped.map(([group, templates]) => (
        <section key={group} aria-labelledby={`sector-${group}`} className="space-y-3">
          <h2 id={`sector-${group}`} className="text-lg font-semibold text-gray-800">{group}</h2>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            {templates.map((t) => (
              <div key={t.id} className="bg-white border border-gray-200 rounded-lg p-4 flex flex-col gap-3">
                <div>
                  <div className="flex items-start justify-between gap-2">
                    <h3 className="font-medium text-gray-900">{t.name}</h3>
                    <span
                      className={`shrink-0 px-2 py-0.5 text-xs rounded-full ${
                        t.is_system ? 'bg-gray-100 text-gray-600' : 'bg-blue-100 text-blue-700'
                      }`}
                    >
                      {t.is_system ? 'Built-in' : 'Yours'}
                    </span>
                  </div>
                  {t.category && <p className="text-xs text-gray-500">{t.category}</p>}
                  <p className="text-sm text-gray-600 mt-1 line-clamp-2">{t.description}</p>
                </div>
                <p className="text-xs text-gray-500">
                  {t.task_count} tasks · {t.estimate_count} estimate lines
                  {t.payload.duration_days ? ` · about ${formatNumber(t.payload.duration_days)} days` : ''}
                </p>
                <div className="flex gap-2 mt-auto">
                  <Button size="sm" variant="primary" onClick={() => navigate(`/projects?template=${t.id}`)}>
                    Use
                  </Button>
                  <Button size="sm" variant="outline" onClick={() => setViewing(t)}>Preview</Button>
                  {!t.is_system && canEdit && (
                    <>
                      {canEdit && <Button size="sm" variant="outline" onClick={() => setEditing(t)}>Edit</Button>}
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => {
                          void confirm({ title: 'Delete template', message: `Delete the template “${t.name}”? Projects made from it are not affected.`, confirmLabel: 'Delete', destructive: true })
                            .then((ok) => { if (ok) remove.mutate(t.id); });
                        }}
                      >
                        Delete
                      </Button>
                    </>
                  )}
                </div>
              </div>
            ))}
          </div>
        </section>
      ))}

      <Modal
        open={viewing !== null}
        onClose={() => setViewing(null)}
        title={viewing?.name ?? ''}
        size="lg"
        footer={
          viewing && (
            <>
              {viewing.is_system && (
                <Button variant="outline" onClick={() => copyToMine(viewing)} isLoading={create.isPending}>
                  Copy to my templates
                </Button>
              )}
              <Button variant="primary" onClick={() => navigate(`/projects?template=${viewing.id}`)}>
                Use this template
              </Button>
            </>
          )
        }
      >
        {viewing && (
          <>
            <p className="text-sm text-gray-600">{viewing.description}</p>
            {(viewing.payload.tasks ?? []).length > 0 && (
              <div>
                <h3 className="text-sm font-semibold text-gray-800 mb-1">Tasks</h3>
                <ol className="list-decimal list-inside text-sm text-gray-700 space-y-0.5">
                  {viewing.payload.tasks!.map((task, i) => (
                    <li key={i}>
                      {task.name} <span className="text-gray-500">· {task.days} days</span>
                    </li>
                  ))}
                </ol>
              </div>
            )}
            {(viewing.payload.estimate_items ?? []).length > 0 && (
              <div>
                <h3 className="text-sm font-semibold text-gray-800 mb-1">Estimate lines (indicative)</h3>
                <ul className="text-sm text-gray-700 space-y-0.5">
                  {viewing.payload.estimate_items!.map((item, i) => (
                    <li key={i}>
                      {item.description} <span className="text-gray-500">· {item.unit} @ {formatCurrency(item.rate)}</span>
                    </li>
                  ))}
                </ul>
                {!!viewing.payload.contingency_pct && (
                  <p className="text-xs text-gray-500 mt-1">
                    Plus {viewing.payload.contingency_pct}% contingency.
                  </p>
                )}
              </div>
            )}
            {viewing.design_template && (
              <p className="text-xs text-gray-500">Design generator: {viewing.design_template}</p>
            )}
          </>
        )}
      </Modal>

      <TemplateEditor
        key={editing === 'new' ? 'new' : (editing?.id ?? 'closed')}
        template={editing === 'new' ? null : editing}
        open={editing !== null}
        sectors={sectors}
        onClose={() => setEditing(null)}
      />
    </div>
  );
}
