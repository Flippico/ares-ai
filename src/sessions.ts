import type { SentItem, Session } from './api';
import { readable, splitPath, splitTool } from './describe';
import { formatNumber, visible } from './skills';

export const stateTitles = {
  working: 'Working now',
  waiting: 'Waiting for you',
  open: 'Open',
  recent: 'Last 24 hours',
} as const satisfies Record<Session['state'], string>;

export const stateTexts = {
  working: 'Working now',
  waiting: 'Waiting for you',
  open: 'Open, not working',
  recent: 'Not active',
} as const satisfies Record<Session['state'], string>;

export type Group = 'prompts' | 'files' | 'commands' | 'tools' | 'added';

export const groupOf = ({ kind }: SentItem): Group => {
  if (kind === 'prompt') return 'prompts';
  if (kind === 'file') return 'files';
  if (kind === 'command') return 'commands';
  // The text of a skill comes in through a tool.
  return kind === 'added' ? 'added' : 'tools';
};

export const keyOf = ({ app, id }: Session) => `${app}:${id}`;

export const projectOf = ({ folder }: Session) => (folder ? splitPath(folder.replace(/\/$/, '')).file : '');

export const titleOf = (session: Session, app: string) =>
  visible(session.title || projectOf(session)) || `${app} session`;

const KB = 1024;

export function sizeText(bytes: number) {
  if (bytes < KB) return `${formatNumber(bytes)} B`;
  if (bytes < KB * KB) return `${formatNumber(Math.round(bytes / KB))} KB`;
  return `${(bytes / KB / KB).toFixed(1)} MB`;
}

// The names that the tools give to what they add.
const added: Record<string, string> = {
  instructions: 'Instructions',
  environment: 'About this Mac',
  session_context: 'About this Mac',
  skill_listing: 'List of your skills',
  invoked_skills: 'Skills in use',
  agent_listing_delta: 'List of agents',
  deferred_tools_delta: 'List of tools',
  mcp_instructions_delta: 'Instructions of connected services',
  hook_additional_context: 'Note from a hook',
};

// What Ares AI puts in the place of a value.
const placeholder = /(\[ares:[a-z0-9-]+:\d+\])/;

// Every second part is a placeholder.
export const splitPlaceholders = (text: string) => text.split(placeholder);

export function sentTitle({ kind, name, tool, helper }: SentItem) {
  const shown = visible(name);
  switch (kind) {
    case 'prompt':
      return helper ? 'Task for a helper agent' : 'Your message';
    case 'file':
      return visible(splitPath(name).file);
    case 'command':
      return shown && name !== tool ? `Output of ${shown}` : 'Output of a command';
    case 'skill':
      return `Skill ${shown}`;
    case 'added':
      return added[name] ?? 'Note from the AI tool';
    default: {
      const connected = splitTool(name);
      if (connected) return visible(`${readable(connected.tool)} from ${readable(connected.service)}`);
      return shown ? `Result of ${readable(shown)}` : 'Result of an action';
    }
  }
}
