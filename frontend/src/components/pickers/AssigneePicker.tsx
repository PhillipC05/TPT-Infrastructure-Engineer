import { useMemo, useState } from 'react';
import { Combobox } from '../ui';
import { useTeam } from '../../hooks/useTeam';
import type { TeamMember } from '../../lib/api';

export interface AssigneePickerProps {
  value: string | null | undefined;
  selectedLabel?: string;
  onChange: (id: string | null, member: TeamMember | null) => void;
  label?: string;
  disabled?: boolean;
}

export function AssigneePicker({ value, selectedLabel, onChange, label = 'Assignee', disabled }: AssigneePickerProps) {
  const [search, setSearch] = useState('');
  const query = useTeam(search);
  const members = useMemo(() => (query.data ?? []).filter((m) => m.is_active), [query.data]);
  const options = useMemo(
    () =>
      members.map((m) => ({
        value: m.id,
        label: `${m.first_name} ${m.last_name}`,
        description: m.role.replace('_', ' '),
      })),
    [members],
  );
  return (
    <Combobox
      value={value ?? ''}
      selectedLabel={selectedLabel}
      options={options}
      onSearch={setSearch}
      loading={query.isFetching}
      label={label}
      placeholder="Search team…"
      disabled={disabled}
      onChange={(id) => onChange(id || null, members.find((m) => m.id === id) ?? null)}
    />
  );
}
