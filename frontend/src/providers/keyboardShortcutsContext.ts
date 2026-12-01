// Context and hook for the keyboard shortcuts provider. Kept apart from the component so that
// providers/KeyboardShortcuts.tsx exports only components (fast refresh depends on it).
import { createContext, useContext } from 'react';

export interface Shortcut {
  id: string;
  key: string;
  ctrl?: boolean;
  meta?: boolean;
  shift?: boolean;
  alt?: boolean;
  description: string;
  category: string;
  preventDefault?: boolean;
}

export interface KeyboardShortcutsContextType {
  shortcuts: Shortcut[];
  isHelpModalOpen: boolean;
  toggleHelpModal: () => void;
}

export const KeyboardShortcutsContext = createContext<KeyboardShortcutsContextType | null>(null);

export const useKeyboardShortcuts = () => {
  const context = useContext(KeyboardShortcutsContext);
  if (!context) {
    throw new Error('useKeyboardShortcuts must be used within KeyboardShortcutsProvider');
  }
  return context;
};

