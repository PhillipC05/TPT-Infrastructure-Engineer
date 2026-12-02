import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Button, Input, Modal, useConfirm } from '../components/ui';
import { ClientPicker } from '../components/pickers';
import { DataTable, type Column } from '../components/masterdata/DataTable';
import { useProjects, projectKeys } from '../hooks/useProjects';
import { useProjectTemplates, templateKeys } from '../hooks/useProjectTemplates';
import { api, type ProjectTemplate } from '../lib/api';
import { useCanWrite } from '../lib/permissions';
import { downloadCsv, toCsv } from '../lib/csv';
import { formatCurrency, formatDate, formatNumber, toDateInputValue } from '../lib/utils';

interface Project {
  id: string;
  name: string;
  description: string | null;
  project_number: string | null;
  client_name: string | null;
  client_id: string | null;
  status: string;
  budget: number | null;
  start_date: string | null;
  end_date: string | null;
  updated_at: string;
}

interface FormState {
  name: string;
  project_number: string;
  client_id: string | null;
  client_name: string;
  status: string;
  description: string;
  budget: string;
  start_date: string;
  end_date: string;
}

const EMPTY_FORM: FormState = {
  name: '',
  project_number: '',
  client_id: null,
  client_name: '',
  status: 'draft',
  description: '',
  budget: '',
  start_date: '',
  end_date: '',
};

const STATUSES = ['draft', 'active', 'completed'];

const statusColors: Record<string, string> = {
  draft: 'bg-gray-100 text-gray-700',
  active: 'bg-green-100 text-green-700',
  completed: 'bg-blue-100 text-blue-700',
  archived: 'bg-red-100 text-red-700',
};

function errorText(e: unknown, fallback: string): string {
  const detail = (e as { response?: { data?: { detail?: unknown } } })?.response?.data?.detail;
  if (typeof detail === 'string') return detail;
  if (Array.isArray(detail) && detail[0]?.msg) return String(detail[0].msg);
  return fallback;
}

type Dialog =
  | { kind: 'pick-template' }
  | { kind: 'create'; template: ProjectTemplate | null }
  | { kind: 'edit'; project: Project }
  | { kind: 'save-template'; project: Project }
  | null;

export default function ProjectsPage() {
  const canEdit = useCanWrite();
  const { confirm, confirmDialog } = useConfirm();
  const queryClient = useQueryClient();
  const [params, setParams] = useSearchParams();
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState('all');
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const query = useProjects(search);
  const templates = useProjectTemplates();

  const [dialog, setDialog] = useState<Dialog>(null);
  const [form, setForm] = useState<FormState>(EMPTY_FORM);
  const [clientLabel, setClientLabel] = useState('');
  const [templateSearch, setTemplateSearch] = useState('');
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [notice, setNotice] = useState<ReactNode>(null);
  const generable = useQuery({
    queryKey: ['design-templates'],
    queryFn: () => api.getDesignTemplates(),
    staleTime: Infinity,
  });
  const [tplName, setTplName] = useState('');

  const refresh = () => queryClient.invalidateQueries({ queryKey: projectKeys.all });

  function startCreate(template: ProjectTemplate | null) {
    setForm({
      ...EMPTY_FORM,
      description: template?.description ?? '',
      start_date: toDateInputValue(new Date()),
    });
    setClientLabel('');
    setFormError(null);
    setDialog({ kind: 'create', template });
  }

  function startEdit(project: Project) {
    setForm({
      name: project.name,
      project_number: project.project_number ?? '',
      client_id: project.client_id,
      client_name: project.client_name ?? '',
      status: project.status,
      description: project.description ?? '',
      budget: project.budget != null ? String(project.budget) : '',
      start_date: project.start_date ?? '',
      end_date: project.end_date ?? '',
    });
    setClientLabel(project.client_name ?? '');
    setFormError(null);
    setDialog({ kind: 'edit', project });
  }

  // A link such as /projects?template=<id> (the "Use" button on the templates screen) opens the
  // form with that template. The state is adjusted while rendering, and the effect only tidies the URL.
  const wantedTemplate = params.get('template');
  const [openedFor, setOpenedFor] = useState<string | null>(null);
  if (wantedTemplate && templates.data && openedFor !== wantedTemplate) {
    setOpenedFor(wantedTemplate);
    const template = templates.data.find((t) => t.id === wantedTemplate) ?? null;
    if (template) {
      setForm({ ...EMPTY_FORM, description: template.description ?? '', start_date: toDateInputValue(new Date()) });
      setClientLabel('');
      setFormError(null);
      setDialog({ kind: 'create', template });
    }
  }
  useEffect(() => {
    if (wantedTemplate && openedFor === wantedTemplate) setParams({}, { replace: true });
  }, [wantedTemplate, openedFor, setParams]);

  async function submit() {
    if (!dialog || (dialog.kind !== 'create' && dialog.kind !== 'edit')) return;
    if (form.name.trim().length < 2) {
      setFormError('Project name needs at least 2 characters.');
      return;
    }
    const budget = form.budget ? parseFloat(form.budget) : undefined;
    if (budget !== undefined && (!Number.isFinite(budget) || budget < 0)) {
      setFormError('Enter a valid budget.');
      return;
    }
    if (form.start_date && form.end_date && form.end_date < form.start_date) {
      setFormError('The end date is before the start date.');
      return;
    }
    setSaving(true);
    setFormError(null);
    try {
      const clientFields = form.client_id ? { client_id: form.client_id } : { client_name: form.client_name || undefined };
      if (dialog.kind === 'edit') {
        await api.updateProject(dialog.project.id, {
          name: form.name.trim(),
          project_number: form.project_number,
          status: form.status,
          description: form.description,
          budget,
          start_date: form.start_date || undefined,
          end_date: form.end_date || undefined,
          ...(form.client_id ? { client_id: form.client_id } : { client_name: form.client_name }),
        });
      } else if (dialog.template) {
        const created = await api.createProjectFromTemplate({
          template_id: dialog.template.id,
          name: form.name.trim(),
          project_number: form.project_number || undefined,
          description: form.description || undefined,
          start_date: form.start_date || undefined,
          budget,
          ...clientFields,
        });
        const canGenerate = (generable.data ?? []).some((t) => t.id === created.design_template);
        setNotice(
          <>
            Created “{created.name}” from {dialog.template.name}: {created.tasks_created} tasks and{' '}
            {created.estimate_items_created} estimate lines. Edit them on the Schedule and Cost Estimator screens.
            {canGenerate && (
              <>
                {' '}
                <Link className="underline font-medium" to={`/designs?template=${created.design_template}&project=${created.id}`}>
                  Generate a design for it
                </Link>
                .
              </>
            )}
          </>,
        );
      } else {
        await api.createProject({
          name: form.name.trim(),
          project_number: form.project_number || undefined,
          description: form.description || undefined,
          budget,
          start_date: form.start_date || undefined,
          end_date: form.end_date || undefined,
          status: form.status,
          ...clientFields,
        });
      }
      setDialog(null);
      await refresh();
    } catch (e) {
      setFormError(errorText(e, 'Could not save the project.'));
    } finally {
      setSaving(false);
    }
  }

  async function archiveProject(project: Project) {
    if (!(await confirm({ title: 'Archive project', message: `Archive “${project.name}”? It disappears from this list but is kept.`, confirmLabel: 'Archive', destructive: true }))) return;
    try {
      await api.deleteProject(project.id);
      await refresh();
    } catch (e) {
      setNotice(errorText(e, 'Could not archive the project.'));
    }
  }

  async function saveTemplate() {
    if (!dialog || dialog.kind !== 'save-template') return;
    if (!tplName.trim()) {
      setFormError('Give the template a name.');
      return;
    }
    setSaving(true);
    setFormError(null);
    try {
      await api.saveProjectAsTemplate(dialog.project.id, { name: tplName.trim() });
      await queryClient.invalidateQueries({ queryKey: templateKeys.all });
      setNotice(`Saved “${tplName.trim()}” as a template. Find it under Master data > Project templates.`);
      setDialog(null);
    } catch (e) {
      setFormError(errorText(e, 'Could not save the template.'));
    } finally {
      setSaving(false);
    }
  }

  const projects = (query.data ?? []) as Project[];
  const visible = projects.filter((p) => filter === 'all' || p.status === filter);

  const shownTemplates = useMemo(() => {
    const q = templateSearch.trim().toLowerCase();
    return (templates.data ?? []).filter(
      (t) => !q || `${t.name} ${t.category ?? ''} ${t.sector} ${t.description ?? ''}`.toLowerCase().includes(q),
    );
  }, [templates.data, templateSearch]);

  const columns: Column<Project>[] = [
    {
      key: 'name',
      header: 'Project',
      render: (p) => (
        <div>
          <Link to={`/projects/${p.id}`} className="font-medium text-gray-900 hover:text-blue-700 hover:underline">{p.name}</Link>
          {p.project_number && <p className="text-xs text-gray-500">{p.project_number}</p>}
        </div>
      ),
    },
    { key: 'client', header: 'Client', render: (p) => p.client_name ?? '—' },
    {
      key: 'status',
      header: 'Status',
      render: (p) => (
        <span className={`px-2 py-1 text-xs font-medium rounded-full ${statusColors[p.status] ?? 'bg-gray-100 text-gray-700'}`}>
          {p.status}
        </span>
      ),
    },
    { key: 'budget', header: 'Budget', align: 'right', render: (p) => formatCurrency(p.budget, { decimals: 0 }) },
    { key: 'start', header: 'Start', render: (p) => formatDate(p.start_date) },
    { key: 'end', header: 'End', render: (p) => formatDate(p.end_date) },
    { key: 'updated', header: 'Updated', render: (p) => formatDate(p.updated_at) },
  ];

  const set = (key: keyof FormState) => (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>) =>
    setForm((f) => ({ ...f, [key]: e.target.value }));

  const formOpen = dialog?.kind === 'create' || dialog?.kind === 'edit';

  return (
    <div className="space-y-6">
    {confirmDialog}
      <div className="flex flex-col sm:flex-row justify-between items-start sm:items-center gap-4">
        <div>
          <h1 className="text-2xl font-bold text-gray-900">Projects</h1>
          <p className="text-gray-500 mt-1">Manage all infrastructure projects</p>
        </div>
        <div className="flex gap-2">
          <Button
            variant="outline"
            disabled={visible.length === 0}
            onClick={() =>
              downloadCsv(
                'projects.csv',
                toCsv(picked.size > 0 ? visible.filter((p) => picked.has(p.id)) : visible, [
                  { header: 'Name', value: (p) => p.name },
                  { header: 'Project number', value: (p) => p.project_number },
                  { header: 'Status', value: (p) => p.status },
                  { header: 'Client', value: (p) => p.client_name },
                  { header: 'Start', value: (p) => p.start_date },
                  { header: 'End', value: (p) => p.end_date },
                  { header: 'Budget', value: (p) => p.budget },
                ]),
              )
            }
          >
            {picked.size > 0 ? `Export ${picked.size} selected` : 'Export CSV'}
          </Button>
        </div>
        {canEdit && (
          <Button variant="primary" onClick={() => { setTemplateSearch(''); setDialog({ kind: 'pick-template' }); }}>
            New project
          </Button>
        )}
      </div>

      {notice && (
        <div role="status" className="bg-green-50 border border-green-200 text-green-800 px-4 py-3 rounded-md text-sm flex justify-between gap-4">
          <span>{notice}</span>
          <button type="button" onClick={() => setNotice(null)} aria-label="Dismiss" className="text-green-700">×</button>
        </div>
      )}

      <div className="flex flex-col sm:flex-row gap-4">
        <Input
          placeholder="Search by name, number or client…"
          aria-label="Search projects"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="flex-1"
        />
        <div className="flex gap-2">
          {['all', ...STATUSES].map((f) => (
            <Button key={f} variant={filter === f ? 'primary' : 'outline'} size="sm" onClick={() => setFilter(f)}>
              {f.charAt(0).toUpperCase() + f.slice(1)}
            </Button>
          ))}
        </div>
      </div>

      <DataTable
        columns={columns}
        rows={visible}
        rowKey={(p) => p.id}
        selected={picked}
        onSelectedChange={setPicked}
        loading={query.isLoading}
        emptyText={search || filter !== 'all' ? 'No projects match.' : 'No projects yet. Create your first one.'}
        actions={(p) => (
          <>
            <Button size="sm" variant="outline" onClick={() => startEdit(p)}>Edit</Button>
            <Button size="sm" variant="ghost" onClick={() => { setTplName(`${p.name} template`); setFormError(null); setDialog({ kind: 'save-template', project: p }); }}>
              Save as template
            </Button>
            {canEdit && <Button size="sm" variant="ghost" onClick={() => archiveProject(p)}>Archive</Button>}
          </>
        )}
      />

      {/* Step 1: choose a template */}
      <Modal
        open={dialog?.kind === 'pick-template'}
        onClose={() => setDialog(null)}
        title="Start a new project"
        size="xl"
        footer={<Button variant="outline" onClick={() => startCreate(null)}>Start without a template</Button>}
      >
        <p className="text-sm text-gray-600">
          Pick the closest project type. You get a starter schedule and estimate to edit, not a finished plan.
        </p>
        <Input
          placeholder="Search project types…"
          aria-label="Search project types"
          value={templateSearch}
          onChange={(e) => setTemplateSearch(e.target.value)}
          autoFocus
        />
        {templates.isLoading && <p className="text-sm text-gray-500">Loading templates…</p>}
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
          {shownTemplates.map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => startCreate(t)}
              className="text-left border border-gray-200 rounded-lg p-3 hover:border-blue-500 hover:bg-blue-50 focus:outline-none focus:ring-2 focus:ring-blue-500"
            >
              <p className="text-xs text-gray-500">{t.sector}</p>
              <p className="font-medium text-gray-900">{t.name}</p>
              <p className="text-xs text-gray-500 mt-1">
                {t.task_count} tasks · {t.estimate_count} lines
                {t.payload.duration_days ? ` · ~${formatNumber(t.payload.duration_days)} days` : ''}
              </p>
            </button>
          ))}
        </div>
        {!templates.isLoading && shownTemplates.length === 0 && (
          <p className="text-sm text-gray-500">No project types match “{templateSearch}”.</p>
        )}
      </Modal>

      {/* Step 2 (or edit): the project form */}
      <Modal
        open={formOpen}
        onClose={() => setDialog(null)}
        title={dialog?.kind === 'edit' ? 'Edit project' : dialog?.kind === 'create' && dialog.template ? `New ${dialog.template.name.toLowerCase()} project` : 'New project'}
        footer={
          <>
            <Button variant="outline" onClick={() => setDialog(null)}>Cancel</Button>
            <Button variant="primary" onClick={submit} isLoading={saving}>
              {dialog?.kind === 'edit' ? 'Save changes' : 'Create project'}
            </Button>
          </>
        }
      >
        {formError && <div className="bg-red-50 border border-red-200 text-red-700 px-3 py-2 rounded text-sm">{formError}</div>}
        <div className="grid grid-cols-2 gap-4">
          <div className="col-span-2">
            <Input label="Name *" value={form.name} onChange={set('name')} placeholder="e.g. Bridge Rehabilitation" autoFocus />
          </div>
          <Input label="Project no." value={form.project_number} onChange={set('project_number')} placeholder="e.g. PRJ-001" />
          <ClientPicker
            value={form.client_id}
            selectedLabel={clientLabel}
            onChange={(id, party) => {
              setForm((f) => ({ ...f, client_id: id, client_name: party?.name ?? '' }));
              setClientLabel(party?.name ?? '');
            }}
          />
          <Input label="Budget (NZD)" type="number" min="0" step="0.01" value={form.budget} onChange={set('budget')} />
          <div>
            <label htmlFor="project-status" className="block text-sm font-medium text-gray-700 mb-1">Status</label>
            <select
              id="project-status"
              value={form.status}
              onChange={set('status')}
              className="w-full border border-gray-300 rounded-md px-3 py-2 text-sm bg-white"
            >
              {STATUSES.map((s) => (
                <option key={s} value={s}>{s.charAt(0).toUpperCase() + s.slice(1)}</option>
              ))}
            </select>
          </div>
          <Input label="Start date" type="date" value={form.start_date} onChange={set('start_date')} />
          {dialog?.kind === 'create' && dialog.template ? (
            <p className="text-xs text-gray-500 self-end pb-2">The end date is worked out from the template schedule.</p>
          ) : (
            <Input label="End date" type="date" value={form.end_date} onChange={set('end_date')} />
          )}
          <div className="col-span-2">
            <label htmlFor="project-description" className="block text-sm font-medium text-gray-700 mb-1">Description</label>
            <textarea
              id="project-description"
              rows={3}
              value={form.description}
              onChange={set('description')}
              className="w-full px-3 py-2 border border-gray-300 rounded-md text-sm focus:outline-none focus:ring-2 focus:ring-blue-500 resize-none"
            />
          </div>
        </div>
      </Modal>

      {/* Save as template */}
      <Modal
        open={dialog?.kind === 'save-template'}
        onClose={() => setDialog(null)}
        title="Save project as template"
        size="sm"
        footer={
          <>
            <Button variant="outline" onClick={() => setDialog(null)}>Cancel</Button>
            <Button variant="primary" onClick={saveTemplate} isLoading={saving}>Save template</Button>
          </>
        }
      >
        {formError && <div className="bg-red-50 border border-red-200 text-red-700 px-3 py-2 rounded text-sm">{formError}</div>}
        <p className="text-sm text-gray-600">
          Copies this project's tasks and estimate lines so new projects can start from them.
        </p>
        <Input label="Template name" value={tplName} onChange={(e) => setTplName(e.target.value)} autoFocus />
      </Modal>
    </div>
  );
}
