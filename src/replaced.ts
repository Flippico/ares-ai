import type { Alert } from './api';

const DAY_MS = 24 * 60 * 60 * 1000;

// The alerts with values that an AI got placeholders for. The list and the counter both use them.
export const replacedIn = (alerts: Alert[]) => alerts.filter(({ action }) => action === 'masked');

const valuesIn = (alerts: Alert[]) => alerts.reduce((sum, { findings }) => sum + findings.length, 0);

// How many values that were, in all and in the last 24 hours.
export function countReplaced(alerts: Alert[]) {
  const replaced = replacedIn(alerts);
  const since = Date.now() - DAY_MS;
  return { total: valuesIn(replaced), day: valuesIn(replaced.filter(({ at }) => at >= since)) };
}
