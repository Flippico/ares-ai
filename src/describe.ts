import type { Alert } from './api';

export const isUnchecked = ({ action, findings }: Alert) =>
  action === 'exposed' && findings.length === 0;

export function splitPath(path: string) {
  const slash = path.lastIndexOf('/');
  const file = path.slice(slash + 1);
  if (slash < 0 || !file) return { file: path, folder: '' };
  return { file, folder: path.slice(0, slash) || '/' };
}

const outcomes = {
  warned: 'Prompt sent with a warning',
  blocked: 'Blocked',
  masked: 'Hidden from Claude',
  exposed: 'Claude saw sensitive data',
} as const satisfies Record<Alert['action'], string>;

function origin({ kind, name }: Alert['source']) {
  if (kind === 'prompt') return 'your prompt';
  return `${kind} ${kind === 'file' ? splitPath(name).file : name}`.trim();
}

export function announcement(alert: Alert) {
  const place = `${alert.project && ` in ${alert.project}`}, ${origin(alert.source)}`;
  if (isUnchecked(alert)) {
    return `Not checked${place}: too large to check, so nothing in it was hidden from Claude.`;
  }
  const labels = [...new Set(alert.findings.map((finding) => finding.label))].join(', ');
  return `${outcomes[alert.action]}${place}: ${labels}.`;
}
