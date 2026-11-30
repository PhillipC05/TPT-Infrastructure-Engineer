import { useState } from 'react';
import { Combobox, type ComboboxOption } from '../ui';
import { useMaterialOptions } from '../../hooks/useMaterials';

export interface MaterialPickerProps {
  value: string | null | undefined;
  selectedLabel?: string;
  onChange: (id: string | null, option: ComboboxOption | null) => void;
  label?: string;
  error?: string;
  disabled?: boolean;
  placeholder?: string;
}

export function MaterialPicker({ value, selectedLabel, onChange, label = 'Material', error, disabled, placeholder }: MaterialPickerProps) {
  const [search, setSearch] = useState('');
  const { options, loading } = useMaterialOptions(search);
  return (
    <Combobox
      value={value ?? ''}
      selectedLabel={selectedLabel}
      options={options}
      onSearch={setSearch}
      loading={loading}
      label={label}
      placeholder={placeholder ?? 'Search materials…'}
      error={error}
      disabled={disabled}
      onChange={(id, option) => onChange(id || null, option)}
    />
  );
}
