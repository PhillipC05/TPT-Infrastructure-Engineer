import { useState } from 'react';
import { Button, Input, Modal } from '../ui';
import { usePartyMutations, type PartyKind } from '../../hooks/useParties';
import type { Party } from '../../lib/api';

interface Props {
  kind: PartyKind;
  open: boolean;
  /** Name typed into the picker, offered as the starting value. */
  initialName?: string;
  onClose: () => void;
  onCreated: (party: Party) => void;
}

function errorText(e: unknown, fallback: string): string {
  const detail = (e as { response?: { data?: { detail?: unknown } } })?.response?.data?.detail;
  return typeof detail === 'string' ? detail : fallback;
}

/** A small "add on the spot" dialog, so a missing client or supplier never blocks a form. */
export function QuickCreateParty({ kind, open, initialName = '', onClose, onCreated }: Props) {
  const label = kind === 'clients' ? 'client' : 'supplier';
  const { create } = usePartyMutations(kind);
  const [name, setName] = useState(initialName);
  const [contact, setContact] = useState('');
  const [email, setEmail] = useState('');
  const [error, setError] = useState<string | null>(null);

  async function save() {
    if (!name.trim()) {
      setError('Name is required.');
      return;
    }
    setError(null);
    try {
      const party = await create.mutateAsync({
        name: name.trim(),
        contact_name: contact.trim() || undefined,
        email: email.trim() || undefined,
      });
      onCreated(party);
    } catch (e) {
      setError(errorText(e, `Could not add the ${label}.`));
    }
  }

  return (
    <Modal
      open={open}
      onClose={onClose}
      title={`New ${label}`}
      size="sm"
      footer={
        <>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button variant="primary" onClick={save} isLoading={create.isPending}>Add {label}</Button>
        </>
      }
    >
      {error && <div className="bg-red-50 border border-red-200 text-red-700 px-3 py-2 rounded text-sm">{error}</div>}
      <Input label="Name" value={name} onChange={(e) => setName(e.target.value)} autoFocus />
      <Input label="Contact" value={contact} onChange={(e) => setContact(e.target.value)} />
      <Input label="Email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
    </Modal>
  );
}
