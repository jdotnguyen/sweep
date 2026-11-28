import { describe, expect, it } from 'vitest';
import { formatBytes, formatCount } from './format';

describe('formatBytes', () => {
  it('formats zero and negatives as 0 B', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(-5)).toBe('0 B');
  });

  it('uses binary units', () => {
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(5 * 1024 ** 3)).toBe('5.0 GB');
    expect(formatBytes(412 * 1024 ** 3)).toBe('412 GB');
  });
});

describe('formatCount', () => {
  it('adds separators', () => {
    expect(formatCount(1234567)).toBe('1,234,567');
  });
});
