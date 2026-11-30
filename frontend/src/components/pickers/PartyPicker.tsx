import { useMemo, useState } from 'react';
import { Combobox } from '../ui';
import { useParties, type PartyKind } from '../../hooks/useParties';
import type { Party } from '../../lib/api';
import { QuickCreateParty } from './QuickCreateParty';

export interface PartyPickerProps {
  /** Selected record id, or '' / null for none. */
  value: string | null | undefined;
  /** Name of the selected record, shown until the list loads or when it is not in the results. */
  selectedLabel?: string;
  onChange: (id: string | null, party: Party | null) => void;
  label?: string;
  error?: string;
  disabled?: boolean;
  /** Offer "+ New …" at the bottom of the list. Defaults to true. */
  allowCreate?: boolean;
}

function PartyPicker({ kind, ...props }: PartyPickerProps & { kind: PartyKind }) {
  const noun = kind === 'clients' ? 'client' : 'supplier';
  const [search, setSearch] = useState('');
  const [creating, setCreating] = useState<string | null>(null);
  const query = useParties(kind, search);

  const options = useMemo(
    () =>
      (query.data ?? []).map((p) => ({
        value: p.id,
        label: p.name,
        description: p.contact_name ?? undefined,
      })),
    [query.data],
  );

  return (
    <>
      <Combobox
        value={props.value ?? ''}
        selectedLabel={props.selectedLabel}
        options={options}
        onSearch={setSearch}
        loading={query.isFetching}
        label={props.label ?? noun.charAt(0).toUpperCase() + noun.slice(1)}
        placeholder={`Search ${noun}s…`}
        error={props.error}
        disabled={props.disabled}
        onChange={(id) => props.onChange(id || null, (query.data ?? []).find((p) => p.id === id) ?? null)}
        onCreate={props.allowCreate === false ? undefined : (typed) => setCreating(typed)}
        createLabel={`New ${noun}`}
      />
      <QuickCreateParty
        key={creating ?? 'closed'}
        kind={kind}
        open={creating !== null}
        initialName={creating ?? ''}
        onClose={() => setCreating(null)}
        onCreated={(party) => {
          setCreating(null);
          props.onChange(party.id, party);
        }}
      />
    </>
  );
}

export function ClientPicker(props: PartyPickerProps) {
  return <PartyPicker kind="clients" {...props} />;
}

export function SupplierPicker(props: PartyPickerProps) {
  return <PartyPicker kind="suppliers" {...props} />;
}
