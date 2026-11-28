// User settings, kept in this app's local storage.

const KEY = 'sweep.settings';

interface Stored {
  permanentDelete: boolean;
}

function load(): Stored {
  try {
    const raw = typeof localStorage !== 'undefined' ? localStorage.getItem(KEY) : null;
    return { permanentDelete: false, ...(raw ? JSON.parse(raw) : {}) };
  } catch {
    return { permanentDelete: false };
  }
}

class Settings {
  /** Off by default (spec: cleanup-review). */
  permanentDelete = $state(load().permanentDelete);

  setPermanentDelete(on: boolean): void {
    this.permanentDelete = on;
    try {
      localStorage.setItem(KEY, JSON.stringify({ permanentDelete: on }));
    } catch {
      // Storage unavailable: the setting lasts for this session only.
    }
  }
}

export const settings = new Settings();
