import type { Alert, Choice, Policy, Rule, Seen, Target } from './api';
import { readable, splitTool } from './describe';
import { count, visible } from './skills';

export type GroupId = 'skills' | 'commands' | 'files' | 'services' | 'tools';

export interface Entry {
  key: string;
  target: Target;
  group: GroupId;
  label: string;
  isCode: boolean;
  detail: string;
  // The key of the service that a connected tool belongs to.
  parent?: string;
  choice: Choice;
  hasRule: boolean;
  // The broader entry this one takes its choice from when it has none of its own.
  follows?: string;
  builtIn: boolean;
  seen?: Seen;
  search: string;
}

interface Text {
  group: GroupId;
  label: string;
  isCode?: boolean;
  detail?: string;
}

const builtInTools = new Map([
  ['Agent', 'Start helper agents'],
  ['Bash', 'Run any command'],
  ['Edit', 'Change files'],
  ['Glob', 'Find files by name'],
  ['Grep', 'Search inside files'],
  ['NotebookEdit', 'Change notebooks'],
  ['Read', 'Read files'],
  ['Skill', 'Use any skill'],
  ['Task', 'Start helper agents'],
  ['WebFetch', 'Open web pages'],
  ['WebSearch', 'Search the web'],
  ['Write', 'Create files'],
]);

// "Read files" as in "an AI tool reads files".
export const toolUse = (name: string) =>
  builtInTools
    .get(name)
    ?.replace(/^\w+/, (verb) => `${verb.toLowerCase()}${verb.endsWith('ch') ? 'es' : 's'}`);

export const keyOf = ({ kind, name }: Target) => `${kind}:${name}`;

function targetText({ kind, name }: Target, services: string[]): Text {
  switch (kind) {
    case 'skill':
      return { group: 'skills', label: name };
    case 'command':
      return { group: 'commands', label: name, isCode: true };
    case 'path':
      return { group: 'files', label: name, isCode: true };
    case 'server':
      return { group: 'services', label: readable(name), detail: 'All actions of this service' };
    case 'new-server':
      return { group: 'services', label: 'Services not used before' };
    case 'tool': {
      const connected = splitTool(name, services);
      if (connected) {
        return {
          group: 'services',
          label: readable(connected.tool),
          detail: `From ${readable(connected.service)}`,
        };
      }
      const label = builtInTools.get(name);
      return label ? { group: 'tools', label, detail: name } : { group: 'tools', label: name };
    }
  }
}

// Broader targets that also cover this one, nearest first.
function broader({ kind, name }: Target, services: string[]): Target[] {
  if (kind === 'tool') {
    const connected = splitTool(name, services);
    return connected ? [{ kind: 'server', name: connected.service }] : [];
  }
  if (kind !== 'command' && kind !== 'path') return [];
  const separator = kind === 'command' ? ' ' : '/';
  const targets: Target[] = [];
  for (let end = name.lastIndexOf(separator); end > 0; end = name.lastIndexOf(separator, end - 1)) {
    targets.push({ kind, name: name.slice(0, end) });
  }
  if (kind === 'command') targets.push({ kind: 'tool', name: 'Bash' });
  else if (name !== '/') targets.push({ kind, name: '/' });
  return targets;
}

// `extra` adds targets that have no rule and were not used yet.
export function entriesOf({ rules, seen }: Policy, extra: Target[] = []): Entry[] {
  const ruleOf = new Map<string, Rule>(rules.map((rule) => [keyOf(rule.target), rule]));
  const seenOf = new Map<string, Seen>(seen.map((item) => [keyOf(item.target), item]));
  const targets = new Map<string, Target>(
    [...rules, ...seen]
      .map(({ target }) => target)
      .concat(extra)
      .map((target) => [keyOf(target), target]),
  );

  const services = [...targets.values()]
    .filter(({ kind }) => kind === 'server')
    .map(({ name }) => name)
    .sort((a, b) => b.length - a.length);

  return [...targets].map(([key, target]) => {
    const own = ruleOf.get(key);
    const above = broader(target, services);
    const inherited = own
      ? undefined
      : above.map((each) => ruleOf.get(keyOf(each))).find((rule) => rule !== undefined);
    const service = above.find(({ kind }) => kind === 'server');
    // The names come from outside. `target` keeps them as they are, for the rules.
    const text = targetText(target, services);
    const { group, isCode = false } = text;
    const label = visible(text.label);
    const detail = visible(text.detail ?? '');
    return {
      key,
      target,
      group,
      label,
      isCode,
      detail,
      parent: service && keyOf(service),
      choice: (own ?? inherited)?.choice ?? 'allow',
      hasRule: own !== undefined,
      follows:
        inherited && inherited.choice !== 'allow'
          ? visible(targetText(inherited.target, services).label)
          : undefined,
      builtIn: own?.builtIn ?? false,
      seen: seenOf.get(key),
      search: `${label} ${detail} ${target.name}`.toLowerCase(),
    };
  });
}

export const entryFor = (policy: Policy, target: Target) =>
  entriesOf(policy, [target]).find(({ key }) => key === keyOf(target));

const strictness: Record<Choice, number> = { block: 2, ask: 1, allow: 0 };

// The strictest first, then the latest used.
export const inOrder = (entries: Entry[]) =>
  entries.toSorted(
    (a, b) =>
      strictness[b.choice] - strictness[a.choice] ||
      (b.seen?.lastUsed ?? 0) - (a.seen?.lastUsed ?? 0) ||
      a.label.localeCompare(b.label),
  );

export const toolsOf = (entries: Entry[], service: Entry) =>
  entries.filter(({ parent }) => parent === service.key);

// The tools of a connected service are shown with it, not in the list.
export const isListed = ({ parent }: Entry, entries: Entry[]) =>
  parent === undefined || !entries.some(({ key }) => key === parent);

export const timesUsed = (seen?: Seen) =>
  seen ? `Used ${seen.count === 1 ? 'once' : count(seen.count, 'time', 'times')}` : 'Not used yet';

// What a rule can decide about the source of an alert. A file has no rule of its own: folders do.
export function targetOf({ kind, name }: Alert['source']): Target | undefined {
  if (!name) return undefined;
  // A command that could not be read is recorded under the name of the tool.
  if (kind === 'command') return { kind: name === 'Bash' ? 'tool' : 'command', name };
  return kind === 'tool' || kind === 'skill' ? { kind, name } : undefined;
}

export function isAbout({ kind, name }: Target, { source }: Alert) {
  switch (kind) {
    case 'path': {
      const path = source.name.replace(/^\/Users\/[^/]+(?=\/|$)/, name.startsWith('~') ? '~' : '$&');
      return source.kind === 'file' && (path === name || path.startsWith(`${name}/`));
    }
    case 'server':
      return source.kind === 'tool' && source.name.startsWith(`mcp__${name}__`);
    case 'new-server':
      return false;
    default:
      return source.kind === kind && source.name === name;
  }
}
