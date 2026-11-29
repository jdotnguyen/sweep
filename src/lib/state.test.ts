import { describe, expect, it } from 'vitest';
import { Selection, isWithin } from './state.svelte';
import type { NodeView } from './types';

function node(id: number, path: string, size: number, extra: Partial<NodeView> = {}): NodeView {
  return {
    id, name: path.split('\\').pop()!, path, kind: 'dir', size, files: 1, modified: 0, tier: 'SAFE',
    ruleId: 'r', ruleName: 'R', category: 'temporary-files', matchedHere: true, deletable: true,
    action: 'delete', childCount: 0, smallBytes: 0, smallFiles: 0, ...extra,
  };
}

describe('isWithin', () => {
  it('respects folder boundaries and case', () => {
    expect(isWithin('C:\\A\\b', 'c:\\a')).toBe(true);
    expect(isWithin('C:\\Ab', 'C:\\A')).toBe(false);
    expect(isWithin('C:\\A', 'C:\\A')).toBe(true);
  });
});

describe('Selection (task 5.1)', () => {
  it('starts empty: nothing is pre-selected', () => {
    const s = new Selection();
    expect(s.count).toBe(0);
    expect(s.total).toBe(0);
  });

  it('never adds DANGER or other non-deletable items', () => {
    const s = new Selection();
    expect(s.add(node(1, 'C:\\Windows\\WinSxS', 10, { deletable: false, tier: 'DANGER' }), 'explorer')).toBe(false);
    expect(s.count).toBe(0);
  });

  it('accepts unknown items only from Explorer or Large Files', () => {
    const s = new Selection();
    const unknown = node(9, 'C:\\Users\\alex\\stuff', 7, { tier: 'UNKNOWN', ruleId: null, matchedHere: false });
    expect(s.add(unknown, 'cleanup')).toBe(false);
    expect(s.add(unknown, 'overview')).toBe(false);
    expect(s.add(unknown, 'dev')).toBe(false);
    expect(s.add(unknown, 'explorer')).toBe(true);
    s.clear();
    expect(s.add(unknown, 'large')).toBe(true);
  });

  it('does not double count nested items', () => {
    const s = new Selection();
    s.add(node(2, 'C:\\T\\inner', 5), 'cleanup');
    s.add(node(1, 'C:\\T', 12), 'cleanup');
    expect(s.count).toBe(1);
    expect(s.total).toBe(12);
    s.add(node(3, 'C:\\T\\other', 3), 'cleanup');
    expect(s.count).toBe(1);
    expect(s.covers(node(3, 'C:\\T\\other', 3))).toBe(true);
  });

  it('toggles', () => {
    const s = new Selection();
    const n = node(1, 'C:\\T', 12);
    s.toggle(n, 'cleanup');
    expect(s.has(1)).toBe(true);
    s.toggle(n, 'cleanup');
    expect(s.has(1)).toBe(false);
  });
});
