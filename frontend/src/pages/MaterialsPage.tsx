import { useMemo, useState } from 'react';
import { Button, Input, Modal, useConfirm } from '../components/ui';
import { SupplierPicker } from '../components/pickers';
import { DataTable, type Column } from '../components/masterdata/DataTable';
import { useInvalidateMaterials, useMaterials } from '../hooks/useMaterials';
import { api } from '../lib/api';
import { useCanWrite } from '../lib/permissions';
import { formatCurrency, formatNumber } from '../lib/utils';
import { downloadCsv, toCsv } from '../lib/csv';
import { apiDetail } from '../lib/apiError';
import { toast } from '../lib/toast';

interface Material {
  id: string;
  name: string;
  category: string;
  unit: string;
  unit_cost: number;
  supplier: string | null;
  supplier_id: string | null;
  grade?: string | null;
  carbon_footprint?: number | null;
  availability: string;
}

interface FormState {
  name: string;
  category: string;
  unit: string;
  unit_cost: string;
  supplier_id: string | null;
  supplier: string;
  grade: string;
  carbon_footprint: string;
  availability: string;
}

const EMPTY_FORM: FormState = {
  name: '',
  category: '',
  unit: '',
  unit_cost: '',
  supplier_id: null,
  supplier: '',
  grade: '',
  carbon_footprint: '',
  availability: 'in_stock',
};

const AVAILABILITY = [
  { value: 'in_stock', label: 'In stock' },
  { value: 'limited', label: 'Limited' },
  { value: 'order_only', label: 'Order only' },
];

const statusColors: Record<string, string> = {
  in_stock: 'bg-green-100 text-green-700',
  limited: 'bg-yellow-100 text-yellow-700',
  order_only: 'bg-red-100 text-red-700',
};

function errorText(e: unknown, fallback: string): string {
  const detail = (e as { response?: { data?: { detail?: unknown } } })?.response?.data?.detail;
  if (typeof detail === 'string') return detail;
  if (Array.isArray(detail) && detail[0]?.msg) return String(detail[0].msg);
  return fallback;
}

export default function MaterialsPage() {
  const canEdit = useCanWrite();
  const { confirm, confirmDialog } = useConfirm();
  const [search, setSearch] = useState('');
  const [categoryFilter, setCategoryFilter] = useState('all');
  const query = useMaterials(search);
  const all = useMaterials('');
  const invalidate = useInvalidateMaterials();

  const [editing, setEditing] = useState<Material | 'new' | null>(null);
  const [form, setForm] = useState<FormState>(EMPTY_FORM);
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [pageError, setPageError] = useState<string | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [importing, setImporting] = useState(false);

  async function onImportFile(file: File | undefined) {
    if (!file) return;
    setImporting(true);
    try {
      const result = await api.importMaterials(file);
      toast.success(`Imported ${result.imported} material${result.imported === 1 ? '' : 's'}.`);
      await invalidate();
    } catch (e) {
      toast.error(apiDetail(e, 'The import failed. Nothing was imported.'));
    } finally {
      setImporting(false);
    }
  }

  const materials = (query.data ?? []) as Material[];
  const categories = useMemo(
    () => ['all', ...Array.from(new Set(((all.data ?? []) as Material[]).map((m) => m.category))).sort()],
    [all.data],
  );
  const visible = materials.filter((m) => categoryFilter === 'all' || m.category === categoryFilter);

  function openNew() {
    setForm(EMPTY_FORM);
    setFormError(null);
    setEditing('new');
  }

  function openEdit(m: Material) {
    setForm({
      name: m.name,
      category: m.category,
      unit: m.unit,
      unit_cost: String(m.unit_cost),
      supplier_id: m.supplier_id,
      supplier: m.supplier ?? '',
      grade: m.grade ?? '',
      carbon_footprint: m.carbon_footprint != null ? String(m.carbon_footprint) : '',
      availability: m.availability,
    });
    setFormError(null);
    setEditing(m);
  }

  async function save() {
    if (!form.name.trim()) return setFormError('Name is required.');
    if (!form.category.trim()) return setFormError('Category is required.');
    if (!form.unit.trim()) return setFormError('Unit is required.');
    const cost = parseFloat(form.unit_cost);
    if (!Number.isFinite(cost) || cost < 0) return setFormError('Enter a valid unit cost.');
    const carbon = form.carbon_footprint ? parseFloat(form.carbon_footprint) : undefined;
    if (carbon !== undefined && (!Number.isFinite(carbon) || carbon < 0)) {
      return setFormError('Enter a valid carbon footprint.');
    }

    setSaving(true);
    setFormError(null);
    const payload = {
      name: form.name.trim(),
      category: form.category.trim(),
      unit: form.unit.trim(),
      unit_cost: cost,
      grade: form.grade || undefined,
      carbon_footprint: carbon,
      availability: form.availability,
      ...(form.supplier_id ? { supplier_id: form.supplier_id } : { supplier: form.supplier || undefined }),
    };
    try {
      if (editing === 'new') await api.createMaterial(payload);
      else if (editing) await api.updateMaterial(editing.id, payload);
      setEditing(null);
      await invalidate();
    } catch (e) {
      setFormError(errorText(e, 'Could not save the material.'));
    } finally {
      setSaving(false);
    }
  }

  async function archive(m: Material) {
    if (!(await confirm({ title: 'Archive material', message: `Archive “${m.name}”? It disappears from this list but is kept.`, confirmLabel: 'Archive', destructive: true }))) return;
    try {
      await api.deleteMaterial(m.id);
      await invalidate();
    } catch (e) {
      setPageError(errorText(e, 'Could not archive the material.'));
    }
  }

  const columns: Column<Material>[] = [
    {
      key: 'name',
      header: 'Material',
      render: (m) => (
        <div>
          <p className="font-medium text-gray-900">{m.name}</p>
          {m.grade && <p className="text-xs text-gray-500">{m.grade}</p>}
        </div>
      ),
    },
    { key: 'category', header: 'Category', render: (m) => m.category },
    { key: 'supplier', header: 'Supplier', render: (m) => m.supplier ?? '—' },
    {
      key: 'cost',
      header: 'Unit cost',
      align: 'right',
      render: (m) => `${formatCurrency(m.unit_cost)} / ${m.unit}`,
    },
    {
      key: 'carbon',
      header: 'Carbon',
      align: 'right',
      render: (m) => (m.carbon_footprint ? `${formatNumber(m.carbon_footprint, 2)} kg CO₂/${m.unit}` : '—'),
    },
    {
      key: 'availability',
      header: 'Availability',
      render: (m) => (
        <span className={`px-2 py-1 text-xs font-medium rounded-full ${statusColors[m.availability] ?? 'bg-gray-100 text-gray-700'}`}>
          {m.availability.replace(/_/g, ' ')}
        </span>
      ),
    },
  ];

  const set = (key: keyof FormState) => (e: React.ChangeEvent<HTMLInputElement | HTMLSelectElement>) =>
    setForm((f) => ({ ...f, [key]: e.target.value }));

  return (
    <div className="space-y-6">
    {confirmDialog}
      <div className="flex justify-between items-center">
        <div>
          <h1 className="text-2xl font-bold text-gray-900">Materials</h1>
          <p className="text-gray-500 mt-1">Construction materials with pricing, suppliers and carbon</p>
        </div>
        <div className="flex gap-2">
          <Button
            variant="outline"
            onClick={() =>
              downloadCsv(
                'materials.csv',
                toCsv(picked.size > 0 ? (query.data ?? []).filter((m) => picked.has(m.id)) : (query.data ?? []), [
                  { header: 'Name', value: (m) => m.name },
                  { header: 'Grade', value: (m) => m.grade },
                  { header: 'Category', value: (m) => m.category },
                  { header: 'Unit', value: (m) => m.unit },
                  { header: 'Unit cost', value: (m) => m.unit_cost },
                  { header: 'Supplier', value: (m) => m.supplier },
                  { header: 'Carbon footprint', value: (m) => m.carbon_footprint },
                  { header: 'Availability', value: (m) => m.availability },
                ]),
              )
            }
          >
            {picked.size > 0 ? `Export ${picked.size} selected` : 'Export CSV'}
          </Button>
          {canEdit && (
            <label className={`inline-flex items-center px-4 py-2 border border-gray-300 rounded-md text-sm font-medium cursor-pointer hover:bg-gray-50 ${importing ? 'opacity-60 pointer-events-none' : ''}`}>
              {importing ? 'Importing…' : 'Import CSV'}
              <input
                type="file"
                accept=".csv,text/csv"
                className="sr-only"
                disabled={importing}
                onChange={(e) => {
                  void onImportFile(e.target.files?.[0]);
                  e.target.value = '';
                }}
              />
            </label>
          )}
          {canEdit && <Button variant="primary" onClick={openNew}>Add material</Button>}
        </div>
      </div>

      {pageError && (
        <div className="bg-red-50 border border-red-200 text-red-700 px-4 py-3 rounded-md text-sm">{pageError}</div>
      )}

      <div className="flex flex-col sm:flex-row gap-4">
        <Input
          placeholder="Search by name, category or supplier…"
          aria-label="Search materials"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="flex-1"
        />
        <div className="flex gap-2 overflow-x-auto pb-2">
          {categories.map((cat) => (
            <Button
              key={cat}
              variant={categoryFilter === cat ? 'primary' : 'outline'}
              size="sm"
              onClick={() => setCategoryFilter(cat)}
              className="whitespace-nowrap"
            >
              {cat.charAt(0).toUpperCase() + cat.slice(1)}
            </Button>
          ))}
        </div>
      </div>

      <DataTable
        columns={columns}
        rows={visible}
        rowKey={(m) => m.id}
        selected={picked}
        onSelectedChange={setPicked}
        loading={query.isLoading}
        emptyText={
          search || categoryFilter !== 'all'
            ? 'No materials match.'
            : 'No materials yet. Add your first material to get started.'
        }
        actions={(m) => (
          <>
            <Button size="sm" variant="outline" onClick={() => openEdit(m)}>Edit</Button>
            {canEdit && <Button size="sm" variant="ghost" onClick={() => archive(m)}>Archive</Button>}
          </>
        )}
      />

      <Modal
        open={editing !== null}
        onClose={() => setEditing(null)}
        title={editing === 'new' ? 'Add material' : 'Edit material'}
        footer={
          <>
            <Button variant="outline" onClick={() => setEditing(null)}>Cancel</Button>
            <Button variant="primary" onClick={save} isLoading={saving}>
              {editing === 'new' ? 'Add material' : 'Save changes'}
            </Button>
          </>
        }
      >
        {formError && <div className="bg-red-50 border border-red-200 text-red-700 px-3 py-2 rounded text-sm">{formError}</div>}
        <Input label="Name *" value={form.name} onChange={set('name')} placeholder="e.g. Concrete 30 MPa" autoFocus />
        <div className="grid grid-cols-2 gap-4">
          <Input label="Category *" value={form.category} onChange={set('category')} placeholder="e.g. Concrete" />
          <Input label="Unit *" value={form.unit} onChange={set('unit')} placeholder="e.g. m³" />
          <Input label="Unit cost (NZD) *" type="number" min="0" step="0.01" value={form.unit_cost} onChange={set('unit_cost')} />
          <SupplierPicker
            value={form.supplier_id}
            selectedLabel={form.supplier}
            onChange={(id, party) => setForm((f) => ({ ...f, supplier_id: id, supplier: party?.name ?? '' }))}
          />
          <Input label="Grade" value={form.grade} onChange={set('grade')} placeholder="e.g. 30 MPa" />
          <Input label="Carbon (kg CO₂ per unit)" type="number" min="0" step="0.01" value={form.carbon_footprint} onChange={set('carbon_footprint')} />
          <div>
            <label htmlFor="material-availability" className="block text-sm font-medium text-gray-700 mb-1">Availability</label>
            <select
              id="material-availability"
              value={form.availability}
              onChange={set('availability')}
              className="w-full border border-gray-300 rounded-md px-3 py-2 text-sm bg-white"
            >
              {AVAILABILITY.map((a) => (
                <option key={a.value} value={a.value}>{a.label}</option>
              ))}
            </select>
          </div>
        </div>
      </Modal>
    </div>
  );
}
