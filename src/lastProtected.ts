import type { AppId } from './api';

const KEY = 'ares.protected';

// The apps that were protected when protection was turned off, so that "Turn on" brings them back.
export function lastProtected(): AppId[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(saved) ? (saved as AppId[]) : [];
  } catch {
    return [];
  }
}

export function rememberProtected(ids: AppId[]) {
  try {
    if (ids.length > 0) localStorage.setItem(KEY, JSON.stringify(ids));
    else localStorage.removeItem(KEY);
  } catch {
    // Then the user chooses again.
  }
}
