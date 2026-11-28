import type { Tier } from './types';

export interface TierMeta {
  label: string;
  short: string;
  color: string;
  description: string;
}

export const TIERS: Record<Tier, TierMeta> = {
  SAFE: {
    label: 'Safe',
    short: 'SAFE',
    color: 'var(--tier-safe)',
    description: 'Regenerates automatically. You will not notice it is gone.',
  },
  'SAFE*': {
    label: 'Safe, with a cost',
    short: 'SAFE*',
    color: 'var(--tier-safestar)',
    description: 'Regenerates, but costs a re-download, a rebuild or a slower first run.',
  },
  CAUTION: {
    label: 'Caution',
    short: 'CAUTION',
    color: 'var(--tier-caution)',
    description: 'Your data, or hard to recreate. Review before removing.',
  },
  DANGER: {
    label: 'Danger',
    short: 'DANGER',
    color: 'var(--tier-danger)',
    description: 'Removing it can break Windows or your programs. Sweep never deletes it.',
  },
  UNKNOWN: {
    label: 'Unknown',
    short: 'UNKNOWN',
    color: 'var(--tier-unknown)',
    description: "Not in Sweep's rules. Sweep shows the facts but gives no advice.",
  },
};

export const TIER_ORDER: Tier[] = ['SAFE', 'SAFE*', 'CAUTION', 'DANGER', 'UNKNOWN'];

export function tierRank(t: Tier): number {
  return TIER_ORDER.indexOf(t);
}

/** Native tools a rule can route to, with their button labels. */
export const NATIVE_TOOLS: Record<string, { label: string; description: string }> = {
  'apps-uninstall': {
    label: 'Uninstall in Settings',
    description: 'Opens Settings > Apps, where you can uninstall the program properly.',
  },
  'dism-cleanup': {
    label: 'Clean up with DISM',
    description: "Runs Microsoft's component cleanup (DISM /StartComponentCleanup) with administrator rights.",
  },
  'storage-sense': {
    label: 'Open Storage Sense',
    description: 'Opens Windows Storage settings, where you can remove previous Windows installations.',
  },
  'docker-prune': {
    label: 'Run docker system prune',
    description: 'Removes unused Docker images, stopped containers and build cache. Volumes are kept.',
  },
  'disk-cleanup': {
    label: 'Open Disk Cleanup',
    description: 'Opens the Windows Disk Cleanup tool for system files.',
  },
};

export function nativeTool(action: string | null | undefined): string | null {
  return action?.startsWith('native:') ? action.slice(7) : null;
}
