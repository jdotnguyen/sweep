import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { setBackend } from '../api';
import { createFakeBackend } from '../fake/backend';
import { app } from '../state.svelte';
import { formatBytes } from '../format';
import Overview from './Overview.svelte';
import SmartCleanup from './SmartCleanup.svelte';
import LargeFiles from './LargeFiles.svelte';
import DevJunk from './DevJunk.svelte';
import InfoPanel from '../components/InfoPanel.svelte';
import VirtualList from '../components/VirtualList.svelte';
import { createRawSnippet } from 'svelte';

let fake: ReturnType<typeof createFakeBackend>;

beforeEach(() => {
  fake = createFakeBackend({ big: false });
  setBackend(fake);
  app.selection.clear();
  app.infoId = null;
});

describe('Overview (task 4.2)', () => {
  it('shows reclaimable totals by tier and the top folders', async () => {
    const expected = await fake.getOverview();
    render(Overview);
    expect(await screen.findByTestId('reclaim-SAFE')).toHaveTextContent(formatBytes(expected.reclaimable.safe));
    expect(screen.getByTestId('reclaim-SAFE*')).toHaveTextContent(formatBytes(expected.reclaimable.safeStar));
    expect(screen.getByTestId('reclaim-CAUTION')).toHaveTextContent(formatBytes(expected.reclaimable.caution));
    expect(screen.getByText('Biggest folders')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Users/ })).toBeInTheDocument();
  });
});

describe('Smart Cleanup (task 4.3)', () => {
  it('starts with nothing selected', async () => {
    render(SmartCleanup);
    await screen.findByRole('heading', { name: 'Temporary files' });
    const boxes = screen.getAllByRole('checkbox') as HTMLInputElement[];
    expect(boxes.length).toBeGreaterThan(5);
    expect(boxes.every((b) => !b.checked)).toBe(true);
    expect(app.selection.total).toBe(0);
  });

  it('expands a grouped row into its locations, each with a size', async () => {
    render(SmartCleanup);
    const row = (await screen.findByText('Chrome cache')).closest('li')!;
    expect(within(row).getByText('2 locations')).toBeInTheDocument();
    await fireEvent.click(within(row).getByRole('button', { name: /2 locations/ }));
    const paths = within(row).getAllByRole('checkbox', { name: /Select C:\\/ });
    expect(paths).toHaveLength(2);
    expect(within(row).getByText(formatBytes(1.1 * 1024 ** 3))).toBeInTheDocument();
  });

  it('category checkbox selects only SAFE and SAFE* rows', async () => {
    render(SmartCleanup);
    const box = await screen.findByRole('checkbox', { name: 'Select all safe items in Your files' });
    // "Your files" only has CAUTION rows, so there is nothing safe to select.
    expect(box).toBeDisabled();
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select all safe items in Developer' }));
    const tiers = [...app.selection.items.values()].map((i) => i.tier);
    expect(tiers.length).toBeGreaterThan(0);
    expect(tiers.every((t) => t === 'SAFE' || t === 'SAFE*')).toBe(true);
  });

  it('native-tool rows have no checkbox', async () => {
    render(SmartCleanup);
    const row = (await screen.findByText('Previous Windows installation (Windows.old)')).closest('li')!;
    expect(within(row).queryByRole('checkbox')).toBeNull();
    expect(within(row).getByRole('button', { name: /Open Storage Sense/ })).toBeInTheDocument();
  });
});

describe('Large Files (task 4.5)', () => {
  it('filters by minimum size', async () => {
    render(LargeFiles);
    await screen.findByText('wedding-final.mkv');
    await fireEvent.change(screen.getByLabelText('Minimum size'), { target: { value: String(5 * 1024 ** 3) } });
    await waitFor(() => expect(screen.queryByText('setup-photoeditor-3.2.exe')).toBeNull());
    const count = screen.getByTestId('large-count').textContent!;
    const files = await fake.getLargeFiles(5 * 1024 ** 3, null);
    expect(count).toContain(`${files.length} files`);
    expect(files.every((f) => f.size >= 5 * 1024 ** 3)).toBe(true);
  });

  it('filters by type', async () => {
    render(LargeFiles);
    await screen.findByText('wedding-final.mkv');
    await fireEvent.click(screen.getByRole('button', { name: /Disk images/ }));
    await waitFor(() => expect(screen.queryByText('wedding-final.mkv')).toBeNull());
    expect(screen.getByText('Win11_24H2_English_x64.iso')).toBeInTheDocument();
  });
});

describe('Dev Junk (task 4.6)', () => {
  it('marks projects untouched for 90+ days as stale', async () => {
    render(DevJunk);
    const old = (await screen.findByRole('heading', { name: /old-portfolio/ })).closest('section')!;
    expect(within(old).getByText('Stale')).toBeInTheDocument();
    const fresh = screen.getByRole('heading', { name: /photo-app/ }).closest('section')!;
    expect(within(fresh).queryByText('Stale')).toBeNull();
  });
});

describe('Info panel (task 4.7)', () => {
  it('explains a rule-matched item', async () => {
    const id = fake.drive.find('C:\\Users\\alex\\AppData\\Local\\npm-cache');
    render(InfoPanel, { id });
    expect(await screen.findByRole('heading', { name: 'npm cache' })).toBeInTheDocument();
    expect(screen.getByText('If you remove it')).toBeInTheDocument();
    expect(screen.getByText(/Future installs download packages again/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Show in File Explorer/ })).toBeInTheDocument();
  });

  it('gives facts but no advice for unknown items, and searches without the user name', async () => {
    const search = vi.spyOn(fake, 'openSearch');
    const id = fake.drive.find('C:\\Users\\alex\\AppData\\Local\\FooBar Tools');
    render(InfoPanel, { id });
    expect(await screen.findByText(/Unknown — not in Sweep's rules/)).toBeInTheDocument();
    expect(screen.queryByText('If you remove it')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: /Search the web/ }));
    expect(search).toHaveBeenCalledOnce();
    const query = search.mock.calls[0][0];
    expect(query).toContain('FooBar Tools');
    expect(query.toLowerCase()).not.toContain('alex');
  });

  it('shows the native tool instead of a delete action for protected items', async () => {
    const id = fake.drive.find('C:\\Windows\\WinSxS');
    render(InfoPanel, { id });
    expect(await screen.findByRole('button', { name: 'Clean up with DISM' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Add to cleanup/ })).toBeNull();
  });
});

describe('VirtualList (task 4.8)', () => {
  it('renders only the visible rows of a 200k-item list', () => {
    const items = Array.from({ length: 200_000 }, (_, i) => i);
    const row = createRawSnippet((n: () => number) => ({ render: () => `<span>row ${n()}</span>` }));
    const { container } = render(VirtualList<number>, { items, rowHeight: 40, row });
    const rendered = container.querySelectorAll('[role="listitem"]').length;
    expect(rendered).toBeGreaterThan(0);
    expect(rendered).toBeLessThan(60);
    expect(container.querySelector('.spacer')!.getAttribute('style')).toContain(`${200_000 * 40}px`);
  });
});

describe('History (task 7.2)', () => {
  async function cleanup(permanent: boolean) {
    const done = new Promise<void>((resolve) => void fake.onCleanDone(() => resolve()));
    const id = fake.drive.find(String.raw`C:\Users\alex\AppData\Roaming\discord\Cache`);
    const plan = await fake.createPlan([id], permanent);
    await fake.executePlan(plan.token, [], permanent);
    await done;
  }

  it('lists cleanups newest first with Recycle Bin restore guidance', async () => {
    const { default: History } = await import('./History.svelte');
    await cleanup(false);
    render(History);
    expect(await screen.findAllByTestId('history-entry')).toHaveLength(1);
    expect(await screen.findByText('Restore it from the Recycle Bin.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Open Recycle Bin/ })).toBeInTheDocument();
    expect(screen.getByText(String.raw`C:\Users\alex\AppData\Roaming\discord\Cache`, { exact: false })).toBeInTheDocument();
  });

  it('says permanently deleted items cannot be restored, with the rule restore method', async () => {
    const { default: History } = await import('./History.svelte');
    await cleanup(true);
    render(History);
    expect(await screen.findByText(/Cannot be restored by Sweep/)).toHaveTextContent('Rebuilt automatically.');
    expect(screen.queryByRole('button', { name: /Open Recycle Bin/ })).toBeNull();
  });
});
