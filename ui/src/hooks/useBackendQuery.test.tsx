// A query of the backend from a component (the mock, the real core as
// WebAssembly): its answer, asked again when the query changes; a refusal.
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { Command } from '../backend/contract.gen';
import { settle } from '../test/edit';
import { useBackendQuery } from './useBackendQuery';

function Name({ start }: { start: string }) {
  const a = useBackendQuery({ type: 'suggestRollName', stock: null, shot: { start } }, (r) =>
    r.type === 'rollName' ? r.name : undefined,
  );
  return <span data-testid="name">{a ? `${a.value} · ${a.current ? 'current' : 'earlier'}` : 'none'}</span>;
}

function Check({ request }: { request: Command | null }) {
  const a = useBackendQuery(
    request,
    (r) => (r.type === 'flatChecked' ? `${r.warnings.length} warnings` : undefined),
    (e) => `refused: ${e.type}`,
  );
  return <span data-testid="check">{a?.current ? a.value : 'none'}</span>;
}

describe('useBackendQuery', () => {
  it('gives the answer, and keeps it while a changed query’s comes', async () => {
    const { rerender } = render(<Name start="2026-07-03" />);
    expect(screen.getByTestId('name').textContent).toBe('none');
    await settle();
    const first = screen.getByTestId('name').textContent;
    expect(first).toMatch(/· current$/);
    rerender(<Name start="2026-01-01" />);
    expect(screen.getByTestId('name').textContent).toBe(first!.replace('current', 'earlier'));
    await settle();
    expect(screen.getByTestId('name').textContent).toMatch(/· current$/);
  });

  it('asks nothing while there’s nothing to ask, and reads a refusal', async () => {
    const { rerender } = render(<Check request={null} />);
    await settle();
    expect(screen.getByTestId('check').textContent).toBe('none');
    rerender(<Check request={{ type: 'checkFlat', flat: '/flats/flat.NEF', folder: '/scans' }} />);
    await settle();
    expect(screen.getByTestId('check').textContent).toBe('0 warnings');
    rerender(<Check request={{ type: 'getVariant', scan: 'no-such-scan', variant: 'default' }} />);
    expect(screen.getByTestId('check').textContent).toBe('none');
    await settle();
    expect(screen.getByTestId('check').textContent).toBe('refused: notFound');
  });
});
