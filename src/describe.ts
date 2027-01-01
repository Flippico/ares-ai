import type { Alert } from './api';
import { foundInMessage, isMessage, messageTitle } from './messages';
import { skillReasonText } from './rules';
import { visible } from './skills';

export const isUnchecked = ({ action, findings }: Alert) =>
  action === 'exposed' && findings.length === 0;

export function splitPath(path: string) {
  const slash = path.lastIndexOf('/');
  const file = path.slice(slash + 1);
  if (slash < 0 || !file) return { file: path, folder: '' };
  return { file, folder: path.slice(0, slash) || '/' };
}

// The home folder as ~.
export const shortPath = (path: string) => path.replace(/^\/Users\/[^/]+(?=\/|$)/, '~');

export const readable = (name: string) => name.replaceAll('_', ' ').trim() || name;

// A service name can contain "__" itself, so known services, longest first, win over the first "__".
export function splitTool(name: string, services: string[] = []) {
  const known = services.find((each) => name.startsWith(`mcp__${each}__`));
  if (known) return { service: known, tool: name.slice(`mcp__${known}__`.length) };
  const [, service, tool] = /^mcp__(.+?)__(.+)$/.exec(name) ?? [];
  return service && tool ? { service, tool } : undefined;
}

const outcomes = {
  warned: 'Prompt sent with a warning',
  blocked: 'Blocked',
  masked: 'Replaced with a placeholder',
  exposed: 'Sensitive data was sent to the AI',
  denied: 'Blocked by your choice',
  'skill-blocked': 'Skill blocked',
  'skill-warned': 'Warning about a skill',
  asked: 'Waiting for your answer',
} as const satisfies Record<Alert['action'], string>;

function origin({ kind, name }: Alert['source']) {
  if (kind === 'prompt') return 'your prompt';
  if (kind === 'file') return `file ${visible(splitPath(name).file)}`.trim();
  const connected = kind === 'tool' ? splitTool(name) : undefined;
  if (connected) return visible(`action ${readable(connected.tool)} from ${readable(connected.service)}`);
  return `${kind === 'tool' ? 'action' : kind} ${visible(name)}`.trim();
}

export function announcement(alert: Alert, app: string) {
  if (isMessage(alert)) {
    const found = foundInMessage(alert);
    const where = `in ${app}${alert.project && `, project ${alert.project}`}`;
    return `${messageTitle(alert, app)} ${where}${found && `: ${found}`}.`;
  }
  const place = ` in ${app}${alert.project && `, project ${alert.project}`}, ${origin(alert.source)}`;
  if (isUnchecked(alert)) {
    return `Not checked${place}: too large to check.`;
  }
  if (alert.skillReason) {
    return `${outcomes[alert.action]}${place}. ${skillReasonText(alert.skillReason)}`;
  }
  const labels = [...new Set(alert.findings.map((finding) => finding.label))].join(', ');
  return `${outcomes[alert.action]}${place}${labels && `: ${labels}`}.`;
}
