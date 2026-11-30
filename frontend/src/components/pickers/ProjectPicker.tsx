import { useState } from 'react';
import { Combobox } from '../ui';
import { useProjectOptions } from '../../hooks/useProjects';

export interface ProjectPickerProps {
  value: string | null | undefined;
  selectedLabel?: string;
  onChange: (id: string | null) => void;
  label?: string;
  hideLabel?: boolean;
  clearable?: boolean;
  className?: string;
  error?: string;
  disabled?: boolean;
  placeholder?: string;
}

export function ProjectPicker({ value, selectedLabel, onChange, label = 'Project', hideLabel, clearable, className, error, disabled, placeholder }: ProjectPickerProps) {
  const [search, setSearch] = useState('');
  const { options, loading } = useProjectOptions(search);
  return (
    <Combobox
      value={value ?? ''}
      selectedLabel={selectedLabel}
      options={options}
      onSearch={setSearch}
      loading={loading}
      label={label}
      hideLabel={hideLabel}
      clearable={clearable}
      className={className}
      placeholder={placeholder ?? 'Search projects…'}
      error={error}
      disabled={disabled}
      onChange={(id) => onChange(id || null)}
    />
  );
}
