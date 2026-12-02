import { useState } from 'react';
import { Button, Input, Modal, useConfirm } from '../ui';
import { DataTable, type Column } from './DataTable';
import { useParties, usePartyMutations, type PartyKind } from '../../hooks/useParties';
import { useCanWrite } from '../../lib/permissions';
import { api, type Party, type PartyInput } from '../../lib/api';
import { downloadCsv, toCsv } from '../../lib/csv';
import { apiDetail } from '../../lib/apiError';
import { toast } from '../../lib/toast';

const EMPTY: Required<Omit<PartyInput, 'is_archived'>> = {
  name: '',
  contact_name: '',
  email: '',
  phone: '',
  address: '',
  notes: '',
  category: '',
  payment_terms: '',
};

function errorText(e: unknown, fallback: string): string {
  const detail = (e as { response?: { data?: { detail?: unknown } } })?.response?.data?.detail;
  if (typeof detail === 'string') return detail;
  if (Array.isArray(detail) && detail[0]?.msg) return String(detail[0].msg);
  return fallback;
}

/** The Clients and Suppliers screens: one implementation, since the records are alike. */
export function PartiesPage({ kind }: { kind: PartyKind }) {
  const canEdit = useCanWrite();
  const { confirm, confirmDialog } = useConfirm();
  const isSupplier = kind === 'suppliers';
  const noun = isSupplier ? 'supplier' : 'client';
  const title = isSupplier ? 'Suppliers' : 'Clients';

  const [search, setSearch] = useState('');
  const [archived, setArchived] = useState(false);
  const query = useParties(kind, search, archived);
  const { create, update, archive } = usePartyMutations(kind);
  const [importing, setImporting] = useState(false);
  const [picked, setPicked] = useState<Set<string>>(new Set());

  async function onImportFile(file: File | undefined) {
    if (!file) return;
    setImporting(true);
    try {
      const result = await api.importParties(kind === 'clients' ? 'client' : 'supplier', file);
      toast.success(`Imported ${result.imported} record${result.imported === 1 ? '' : 's'}.`);
      await query.refetch();
    } catch (e) {
      toast.error(apiDetail(e, 'The import failed. Nothing was imported.'));
    } finally {
      setImporting(false);
    }
  }

  const [editing, setEditing] = useState<Party | 'new' | null>(null);
  const [form, setForm] = useState(EMPTY);
  const [error, setError] = useState<string | null>(null);

  function openNew() {
    setForm(EMPTY);
    setError(null);
    setEditing('new');
  }

  function openEdit(party: Party) {
    setForm({
      name: party.name,
      contact_name: party.contact_name ?? '',
      email: party.email ?? '',
      phone: party.phone ?? '',
      address: party.address ?? '',
      notes: party.notes ?? '',
      category: party.category ?? '',
      payment_terms: party.payment_terms ?? '',
    });
    setError(null);
    setEditing(party);
  }

  async function save() {
    if (!form.name.trim()) {
      setError('Name is required.');
      return;
    }
    setError(null);
    const input: PartyInput = { ...form, name: form.name.trim() };
    try {
      if (editing === 'new') await create.mutateAsync(input);
      else if (editing) await update.mutateAsync({ id: editing.id, input });
      setEditing(null);
    } catch (e) {
      setError(errorText(e, `Could not save the ${noun}.`));
    }
  }

  const columns: Column<Party>[] = [
    { key: 'name', header: 'Name', render: (p) => <span className="font-medium text-gray-900">{p.name}</span> },
    { key: 'contact', header: 'Contact', render: (p) => p.contact_name ?? '—' },
    { key: 'email', header: 'Email', render: (p) => p.email ?? '—' },
    { key: 'phone', header: 'Phone', render: (p) => p.phone ?? '—' },
    ...(isSupplier
      ? [
          { key: 'category', header: 'Category', render: (p: Party) => p.category ?? '—' },
          { key: 'terms', header: 'Payment terms', render: (p: Party) => p.payment_terms ?? '—' },
        ]
      : []),
  ];

  const set = (key: keyof typeof EMPTY) => (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
    setForm((f) => ({ ...f, [key]: e.target.value }));

  return (
    <div className="space-y-6">
    {confirmDialog}
      <div className="flex flex-col sm:flex-row justify-between items-start sm:items-center gap-4">
        <div>
          <h1 className="text-2xl font-bold text-gray-900">{title}</h1>
          <p className="text-gray-500 mt-1">
            {isSupplier
              ? 'Companies you buy materials from. Pick them on materials and purchase orders.'
              : 'Organisations you deliver projects for. Pick them when creating a project.'}
          </p>
        </div>
        <div className="flex gap-2">
          <Button
            variant="outline"
            onClick={() =>
              downloadCsv(
                `${title.toLowerCase()}.csv`,
                toCsv(picked.size > 0 ? (query.data ?? []).filter((p) => picked.has(p.id)) : (query.data ?? []), [
                  { header: 'Name', value: (p: Party) => p.name },
                  { header: 'Contact', value: (p: Party) => p.contact_name },
                  { header: 'Email', value: (p: Party) => p.email },
                  { header: 'Phone', value: (p: Party) => p.phone },
                  { header: 'Address', value: (p: Party) => p.address },
                  { header: 'Category', value: (p: Party) => p.category },
                  { header: 'Payment terms', value: (p: Party) => p.payment_terms },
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
          {canEdit && <Button variant="primary" onClick={openNew}>New {noun}</Button>}
        </div>
      </div>

      <div className="flex flex-col sm:flex-row gap-4 sm:items-center">
        <Input
          placeholder={`Search ${title.toLowerCase()}…`}
          aria-label={`Search ${title.toLowerCase()}`}
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="flex-1"
        />
        <label className="flex items-center gap-2 text-sm text-gray-600 whitespace-nowrap">
          <input type="checkbox" checked={archived} onChange={(e) => setArchived(e.target.checked)} />
          Show archived
        </label>
      </div>

      <DataTable
        columns={columns}
        rows={query.data ?? []}
        rowKey={(p) => p.id}
        selected={picked}
        onSelectedChange={setPicked}
        loading={query.isLoading}
        emptyText={search ? `No ${title.toLowerCase()} match “${search}”.` : `No ${title.toLowerCase()} yet.`}
        actions={(p) => (
          <>
            {canEdit && <Button size="sm" variant="outline" onClick={() => openEdit(p)}>Edit</Button>}
            {canEdit && (archived ? (
              <Button
                size="sm"
                variant="outline"
                onClick={() => update.mutate({ id: p.id, input: { is_archived: false } })}
              >
                Restore
              </Button>
            ) : (
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  void confirm({ title: 'Archive party', message: `Archive ${p.name}? Existing records keep their link.`, confirmLabel: 'Archive', destructive: true })
                    .then((ok) => { if (ok) archive.mutate(p.id); });
                }}
              >
                Archive
              </Button>
            ))}
          </>
        )}
      />

      <Modal
        open={editing !== null}
        onClose={() => setEditing(null)}
        title={editing === 'new' ? `New ${noun}` : `Edit ${noun}`}
        footer={
          <>
            <Button variant="outline" onClick={() => setEditing(null)}>Cancel</Button>
            <Button variant="primary" onClick={save} isLoading={create.isPending || update.isPending}>
              Save
            </Button>
          </>
        }
      >
        {error && <div className="bg-red-50 border border-red-200 text-red-700 px-3 py-2 rounded text-sm">{error}</div>}
        <Input label="Name *" value={form.name} onChange={set('name')} autoFocus />
        <div className="grid grid-cols-2 gap-4">
          <Input label="Contact" value={form.contact_name} onChange={set('contact_name')} />
          <Input label="Phone" value={form.phone} onChange={set('phone')} />
        </div>
        <Input label="Email" type="email" value={form.email} onChange={set('email')} />
        {isSupplier && (
          <div className="grid grid-cols-2 gap-4">
            <Input label="Category" value={form.category} onChange={set('category')} placeholder="e.g. Aggregates" />
            <Input label="Payment terms" value={form.payment_terms} onChange={set('payment_terms')} placeholder="e.g. 20th of month" />
          </div>
        )}
        <div>
          <label htmlFor="party-address" className="block text-sm font-medium text-gray-700 mb-1">Address</label>
          <textarea
            id="party-address"
            rows={2}
            value={form.address}
            onChange={set('address')}
            className="w-full px-3 py-2 border border-gray-300 rounded-md text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
          />
        </div>
        <div>
          <label htmlFor="party-notes" className="block text-sm font-medium text-gray-700 mb-1">Notes</label>
          <textarea
            id="party-notes"
            rows={2}
            value={form.notes}
            onChange={set('notes')}
            className="w-full px-3 py-2 border border-gray-300 rounded-md text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
          />
        </div>
      </Modal>
    </div>
  );
}
