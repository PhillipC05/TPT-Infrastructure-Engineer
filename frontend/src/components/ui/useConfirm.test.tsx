// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { useConfirm } from './useConfirm';

// A minimal host: one button asks for confirmation and records the answer.
function Host({ onAnswer }: { onAnswer: (ok: boolean) => void }) {
  const { confirm, confirmDialog } = useConfirm();
  return (
    <div>
      <button
        type="button"
        onClick={() => {
          void confirm({ title: 'Delete design', message: 'Delete it?', confirmLabel: 'Delete', destructive: true }).then(onAnswer);
        }}
      >
        ask
      </button>
      {confirmDialog}
    </div>
  );
}

describe('useConfirm', () => {
  it('resolves true when the user confirms', async () => {
    const onAnswer = vi.fn();
    render(<Host onAnswer={onAnswer} />);

    fireEvent.click(screen.getByText('ask'));
    expect(screen.getByRole('dialog')).toBeTruthy();
    expect(screen.getByText('Delete it?')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Delete' }));
    await vi.waitFor(() => expect(onAnswer).toHaveBeenCalledWith(true));
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('resolves false when the user cancels', async () => {
    const onAnswer = vi.fn();
    render(<Host onAnswer={onAnswer} />);

    fireEvent.click(screen.getByText('ask'));
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await vi.waitFor(() => expect(onAnswer).toHaveBeenCalledWith(false));
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('resolves false on Escape', async () => {
    const onAnswer = vi.fn();
    render(<Host onAnswer={onAnswer} />);

    fireEvent.click(screen.getByText('ask'));
    fireEvent.keyDown(document, { key: 'Escape' });
    await vi.waitFor(() => expect(onAnswer).toHaveBeenCalledWith(false));
  });
});
