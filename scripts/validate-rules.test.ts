// @vitest-environment node
import { describe, expect, it } from 'vitest';
// @ts-expect-error -- plain ES module without type declarations
import { validatePack } from './validate-rules.mjs';

const valid = `
- id: chrome-cache
  name: Chrome cache
  os: [windows]
  category: browser-caches
  tier: SAFE
  match:
    paths: ["%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache"]
  what: Copies of pages.
  creator: Google Chrome
  if_removed: Pages load slower at first.
  restore: Rebuilt automatically.
  action: delete
  sources: ["Chrome Help"]
`;

describe('rules.schema.json', () => {
  it('accepts a valid rule', () => {
    expect(validatePack('ok.yaml', valid)).toEqual([]);
  });

  it('rejects a missing if_removed and names the rule', () => {
    const errors: string[] = validatePack('bad.yaml', valid.replace('  if_removed: Pages load slower at first.\n', ''));
    expect(errors.some((e) => e.includes("chrome-cache") && e.includes('if_removed'))).toBe(true);
  });

  it('rejects dir_name without requires_sibling', () => {
    const yaml = valid.replace('paths: ["%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache"]', 'dir_name: cache');
    expect(validatePack('bad.yaml', yaml).length).toBeGreaterThan(0);
  });

  it('rejects unanchored paths and backslashes', () => {
    expect(validatePack('bad.yaml', valid.replace('%LOCALAPPDATA%/Google', '**/Google')).length).toBeGreaterThan(0);
    expect(validatePack('bad.yaml', valid.replace('%LOCALAPPDATA%/Google', '%LOCALAPPDATA%\\\\Google')).length).toBeGreaterThan(0);
  });

  it('rejects unknown tiers, actions and fields', () => {
    expect(validatePack('bad.yaml', valid.replace('tier: SAFE', 'tier: MAYBE')).length).toBeGreaterThan(0);
    expect(validatePack('bad.yaml', valid.replace('action: delete', 'action: native:format-disk')).length).toBeGreaterThan(0);
    expect(validatePack('bad.yaml', valid.replace('action: delete', 'action: delete\n  colour: red')).length).toBeGreaterThan(0);
  });

  it('rejects a DANGER rule that deletes', () => {
    expect(validatePack('bad.yaml', valid.replace('tier: SAFE', 'tier: DANGER')).length).toBeGreaterThan(0);
  });
});
