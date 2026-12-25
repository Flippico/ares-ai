import type { Choice, Policy, Rule, Seen, Target } from './api';
import { readable, splitTool } from './describe';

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

const keyOf = ({ kind, name }: Target) => `${kind}:${name}`;

function targetText({ kind, name }: Target, services: string[]): Text {
  switch (kind) {
    case 'skill':
      return { group: 'skills', label: name };
    case 'command':
      return { group: 'commands', label: name, isCode: true };
    case 'path':
      return { group: 'files', label: name, isCode: true };
    case 'server':
      return { group: 'services', label: readable(name), detail: 'All tools of this service' };
    case 'new-server':
      return { group: 'services', label: 'Services Claude hasn’t used before' };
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

export function entriesOf({ rules, seen }: Policy): Entry[] {
  const ruleOf = new Map<string, Rule>(rules.map((rule) => [keyOf(rule.target), rule]));
  const seenOf = new Map<string, Seen>(seen.map((item) => [keyOf(item.target), item]));
  const targets = new Map<string, Target>(
    [...rules, ...seen].map(({ target }) => [keyOf(target), target]),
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
    const { group, label, isCode = false, detail = '' } = targetText(target, services);
    return {
      key,
      target,
      group,
      label,
      isCode,
      detail,
      parent: service && keyOf(service),
      choice: (own ?? inherited)?.choice ?? 'allow',
      follows:
        inherited && inherited.choice !== 'allow'
          ? targetText(inherited.target, services).label
          : undefined,
      builtIn: own?.builtIn ?? false,
      seen: seenOf.get(key),
      search: `${label} ${detail} ${target.name}`.toLowerCase(),
    };
  });
}

interface Rank {
  strictness: number;
  lastUsed: number;
}

export type Ranks = Map<string, Rank>;

const strictness: Record<Choice, number> = { block: 2, ask: 1, allow: 0 };

const byRank = (a: Rank, b: Rank) => b.strictness - a.strictness || b.lastUsed - a.lastUsed;

// Keeps the place an entry first had, so a row never moves while its choice is being changed.
// A service and its tools stay together, placed by the strictest and latest of them.
export function inOrder(entries: Entry[], ranks: Ranks): Entry[] {
  const rankOf = ({ key, choice, seen }: Entry) => {
    const known = ranks.get(key);
    if (known) return known;
    const rank = { strictness: strictness[choice], lastUsed: seen?.lastUsed ?? 0 };
    ranks.set(key, rank);
    return rank;
  };
  const families = new Map<string, { rank: Rank; members: Entry[] }>();
  for (const entry of entries) {
    const key = entry.parent ?? entry.key;
    const rank = rankOf(entry);
    const family = families.get(key);
    if (family) {
      family.members.push(entry);
      family.rank = {
        strictness: Math.max(family.rank.strictness, rank.strictness),
        lastUsed: Math.max(family.rank.lastUsed, rank.lastUsed),
      };
    } else {
      families.set(key, { rank, members: [entry] });
    }
  }
  return [...families]
    .sort(([a, one], [b, other]) => byRank(one.rank, other.rank) || a.localeCompare(b))
    .flatMap(([, { members }]) =>
      members.sort(
        (a, b) =>
          Number(a.parent !== undefined) - Number(b.parent !== undefined) ||
          byRank(rankOf(a), rankOf(b)) ||
          a.label.localeCompare(b.label),
      ),
    );
}
