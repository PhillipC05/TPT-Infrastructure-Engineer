import { useState } from 'react';
import { Button, Input, Modal } from '../ui';
import { useTemplateMutations } from '../../hooks/useProjectTemplates';
import type { ProjectTemplate, TemplateEstimateItem, TemplateTask } from '../../lib/api';

interface Props {
  /** The template to edit, or null to create one. */
  template: ProjectTemplate | null;
  open: boolean;
  sectors: string[];
  onClose: () => void;
}

interface TaskRow {
  name: string;
  days: string;
  /** 0-based indexes of every task this one follows. The dropdown edits the first. */
  deps: number[];
}

interface LineRow {
  description: string;
  unit: string;
  quantity: string;
  rate: string;
  category: string;
}

function errorText(e: unknown, fallback: string): string {
  const detail = (e as { response?: { data?: { detail?: unknown } } })?.response?.data?.detail;
  if (typeof detail === 'string') return detail;
  if (Array.isArray(detail) && detail[0]?.msg) return String(detail[0].msg);
  return fallback;
}

function toTaskRows(tasks: TemplateTask[] | undefined): TaskRow[] {
  return (tasks ?? []).map((t) => ({
    name: t.name,
    days: String(t.days),
    deps: t.depends_on ?? [],
  }));
}

function toLineRows(items: TemplateEstimateItem[] | undefined): LineRow[] {
  return (items ?? []).map((i) => ({
    description: i.description,
    unit: i.unit,
    quantity: String(i.quantity),
    rate: String(i.rate),
    category: i.category ?? '',
  }));
}

/** Edit an organisation template: its details, task list and estimate lines. */
export function TemplateEditor({ template, open, sectors, onClose }: Props) {
  const { create, update } = useTemplateMutations();
  const [name, setName] = useState(template?.name ?? '');
  const [sector, setSector] = useState(template?.sector ?? 'General');
  const [category, setCategory] = useState(template?.category ?? '');
  const [description, setDescription] = useState(template?.description ?? '');
  const [designTemplate, setDesignTemplate] = useState(template?.design_template ?? '');
  const [duration, setDuration] = useState(String(template?.payload.duration_days ?? ''));
  const [contingency, setContingency] = useState(String(template?.payload.contingency_pct ?? '0'));
  const [tasks, setTasks] = useState<TaskRow[]>(toTaskRows(template?.payload.tasks));
  const [lines, setLines] = useState<LineRow[]>(toLineRows(template?.payload.estimate_items));
  const [error, setError] = useState<string | null>(null);

  const setTask = (i: number, patch: Partial<TaskRow>) =>
    setTasks((rows) => rows.map((r, idx) => (idx === i ? { ...r, ...patch } : r)));
  const setLine = (i: number, patch: Partial<LineRow>) =>
    setLines((rows) => rows.map((r, idx) => (idx === i ? { ...r, ...patch } : r)));

  function removeTask(index: number) {
    // Later tasks that followed this one, or came after it, shift down by one.
    setTasks((rows) =>
      rows
        .filter((_, i) => i !== index)
        .map((r) => ({
          ...r,
          deps: r.deps.filter((d) => d !== index).map((d) => (d > index ? d - 1 : d)),
        })),
    );
  }

  async function save() {
    if (!name.trim()) {
      setError('Name is required.');
      return;
    }
    const payloadTasks: TemplateTask[] = [];
    for (const [i, row] of tasks.entries()) {
      const days = parseInt(row.days, 10);
      if (!row.name.trim() || !Number.isFinite(days) || days < 1) {
        setError(`Task ${i + 1} needs a name and at least 1 day.`);
        return;
      }
      payloadTasks.push({ name: row.name.trim(), days, depends_on: row.deps });
    }
    const payloadLines: TemplateEstimateItem[] = [];
    for (const [i, row] of lines.entries()) {
      const quantity = parseFloat(row.quantity);
      const rate = parseFloat(row.rate);
      if (!row.description.trim() || !row.unit.trim() || !Number.isFinite(quantity) || !Number.isFinite(rate)) {
        setError(`Estimate line ${i + 1} needs a description, unit, quantity and rate.`);
        return;
      }
      payloadLines.push({
        description: row.description.trim(),
        unit: row.unit.trim(),
        quantity,
        rate,
        category: row.category.trim() || null,
      });
    }

    const input = {
      name: name.trim(),
      sector: sector.trim() || 'General',
      category: category.trim(),
      description: description.trim(),
      design_template: designTemplate.trim(),
      payload: {
        duration_days: parseInt(duration, 10) || null,
        contingency_pct: parseFloat(contingency) || 0,
        tasks: payloadTasks,
        estimate_items: payloadLines,
      },
    };
    setError(null);
    try {
      if (template) await update.mutateAsync({ id: template.id, input });
      else await create.mutateAsync(input);
      onClose();
    } catch (e) {
      setError(errorText(e, 'Could not save the template.'));
    }
  }

  return (
    <Modal
      open={open}
      onClose={onClose}
      title={template ? 'Edit template' : 'New template'}
      size="xl"
      footer={
        <>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button variant="primary" onClick={save} isLoading={create.isPending || update.isPending}>Save</Button>
        </>
      }
    >
      {error && <div className="bg-red-50 border border-red-200 text-red-700 px-3 py-2 rounded text-sm">{error}</div>}

      <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
        <Input label="Name *" value={name} onChange={(e) => setName(e.target.value)} />
        <div>
          <Input label="Sector" value={sector} onChange={(e) => setSector(e.target.value)} list="template-sectors" />
          <datalist id="template-sectors">
            {sectors.map((s) => <option key={s} value={s} />)}
          </datalist>
        </div>
        <Input label="Category" value={category} onChange={(e) => setCategory(e.target.value)} />
        <Input label="Design generator id" value={designTemplate} onChange={(e) => setDesignTemplate(e.target.value)} helperText="Optional, e.g. retaining_wall" />
        <Input label="Typical duration (days)" type="number" min="1" value={duration} onChange={(e) => setDuration(e.target.value)} />
        <Input label="Contingency (%)" type="number" min="0" step="0.5" value={contingency} onChange={(e) => setContingency(e.target.value)} />
      </div>
      <div>
        <label htmlFor="tpl-desc" className="block text-sm font-medium text-gray-700 mb-1">Description</label>
        <textarea
          id="tpl-desc"
          rows={2}
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          className="w-full px-3 py-2 border border-gray-300 rounded-md text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
        />
      </div>

      <section aria-labelledby="tpl-tasks" className="space-y-2">
        <div className="flex items-center justify-between">
          <h3 id="tpl-tasks" className="text-sm font-semibold text-gray-800">Tasks</h3>
          <Button size="sm" variant="outline" onClick={() => setTasks((r) => [...r, { name: '', days: '5', deps: r.length ? [r.length - 1] : [] }])}>
            Add task
          </Button>
        </div>
        {tasks.length === 0 && <p className="text-sm text-gray-500">No tasks. Projects made from this template start with an empty schedule.</p>}
        {tasks.map((row, i) => (
          <div key={i} className="grid grid-cols-12 gap-2 items-center">
            <span className="col-span-1 text-sm text-gray-500 text-right">{i + 1}.</span>
            <input
              aria-label={`Task ${i + 1} name`}
              value={row.name}
              onChange={(e) => setTask(i, { name: e.target.value })}
              className="col-span-6 border border-gray-300 rounded-md px-2 py-1.5 text-sm"
              placeholder="Task name"
            />
            <input
              aria-label={`Task ${i + 1} days`}
              type="number"
              min="1"
              value={row.days}
              onChange={(e) => setTask(i, { days: e.target.value })}
              className="col-span-2 border border-gray-300 rounded-md px-2 py-1.5 text-sm"
            />
            <select
              aria-label={`Task ${i + 1} follows`}
              value={row.deps.length > 0 ? String(row.deps[0] + 1) : ''}
              onChange={(e) => setTask(i, { deps: e.target.value ? [Number(e.target.value) - 1] : [] })}
              className="col-span-2 border border-gray-300 rounded-md px-2 py-1.5 text-sm bg-white"
            >
              <option value="">Starts first</option>
              {tasks.slice(0, i).map((_, j) => (
                <option key={j} value={j + 1}>After {j + 1}</option>
              ))}
            </select>
            <button type="button" aria-label={`Remove task ${i + 1}`} onClick={() => removeTask(i)} className="col-span-1 text-gray-400 hover:text-red-600">
              ×
            </button>
          </div>
        ))}
      </section>

      <section aria-labelledby="tpl-lines" className="space-y-2">
        <div className="flex items-center justify-between">
          <h3 id="tpl-lines" className="text-sm font-semibold text-gray-800">Estimate lines</h3>
          <Button size="sm" variant="outline" onClick={() => setLines((r) => [...r, { description: '', unit: 'm', quantity: '1', rate: '0', category: '' }])}>
            Add line
          </Button>
        </div>
        {lines.length === 0 && <p className="text-sm text-gray-500">No estimate lines.</p>}
        {lines.map((row, i) => (
          <div key={i} className="grid grid-cols-12 gap-2 items-center">
            <input aria-label={`Line ${i + 1} description`} value={row.description} onChange={(e) => setLine(i, { description: e.target.value })} className="col-span-4 border border-gray-300 rounded-md px-2 py-1.5 text-sm" placeholder="Description" />
            <input aria-label={`Line ${i + 1} unit`} value={row.unit} onChange={(e) => setLine(i, { unit: e.target.value })} className="col-span-1 border border-gray-300 rounded-md px-2 py-1.5 text-sm" placeholder="Unit" />
            <input aria-label={`Line ${i + 1} quantity`} type="number" step="any" value={row.quantity} onChange={(e) => setLine(i, { quantity: e.target.value })} className="col-span-2 border border-gray-300 rounded-md px-2 py-1.5 text-sm" />
            <input aria-label={`Line ${i + 1} rate`} type="number" step="any" value={row.rate} onChange={(e) => setLine(i, { rate: e.target.value })} className="col-span-2 border border-gray-300 rounded-md px-2 py-1.5 text-sm" />
            <input aria-label={`Line ${i + 1} category`} value={row.category} onChange={(e) => setLine(i, { category: e.target.value })} className="col-span-2 border border-gray-300 rounded-md px-2 py-1.5 text-sm" placeholder="Category" />
            <button type="button" aria-label={`Remove line ${i + 1}`} onClick={() => setLines((r) => r.filter((_, idx) => idx !== i))} className="col-span-1 text-gray-400 hover:text-red-600">
              ×
            </button>
          </div>
        ))}
      </section>
    </Modal>
  );
}
