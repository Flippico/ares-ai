import type { AddedKind } from './components/AddRule';
import { inOrder, isListed, timesUsed, toolsOf } from './targets';
import type { Entry, GroupId } from './targets';
import { count } from './skills';
import { lastTime } from './when';

export interface RuleGroup {
  title: string;
  entries: Entry[];
  // Shown when the group has no entries. Without it the group is left out.
  empty?: string;
}

export const addedKinds: Partial<Record<GroupId, AddedKind>> = {
  commands: 'command',
  files: 'path',
  skills: 'skill',
};

export const emptyTexts: Record<GroupId, { title: string; text: string }> = {
  commands: { title: 'No commands yet', text: 'Commands show up here after Claude Code uses them.' },
  files: { title: 'No folders yet', text: 'Add a folder or file that Claude should not open without asking.' },
  services: { title: 'No services yet', text: 'Services show up here after Claude Code uses them.' },
  tools: { title: 'No tools yet', text: 'Tools show up here after Claude Code uses them.' },
  skills: { title: 'No skills yet', text: 'Skills show up here after Claude Code uses them.' },
};

export function listed(all: Entry[], group: GroupId) {
  const own = all.filter((entry) => entry.group === group);
  return inOrder(own.filter((entry) => isListed(entry, own)));
}

// A service is also found by the names of its tools.
export const isMatch = (entry: Entry, query: string, all: Entry[]) =>
  [entry, ...toolsOf(all, entry)].some(({ search }) => search.includes(query));

export function groupsOf(group: GroupId, entries: Entry[]): RuleGroup[] {
  const where = (title: string, matches: (entry: Entry) => boolean): RuleGroup => ({
    title,
    entries: entries.filter(matches),
  });
  switch (group) {
    case 'files':
      return [
        where('Set by Ares AI', ({ builtIn }) => builtIn),
        { ...where('Your rules', ({ builtIn }) => !builtIn), empty: emptyTexts.files.text },
      ];
    case 'services':
    case 'tools': {
      const isNew = ({ target }: Entry) => target.kind === 'new-server';
      return [
        where('Used by Claude', ({ seen }) => seen !== undefined),
        where('Not used yet', (entry) => !entry.seen && !isNew(entry)),
        where('New services', isNew),
      ];
    }
    default:
      return [
        where('Your rules', ({ hasRule }) => hasRule),
        where('No rule yet', ({ hasRule }) => !hasRule),
      ];
  }
}

export function detailOf(entry: Entry, all: Entry[]) {
  const { target, builtIn, follows, seen, detail, parent } = entry;
  if (target.kind === 'path') return builtIn ? 'You can change this rule' : 'Set by you';
  if (target.kind === 'new-server') return 'Set by Ares AI';
  const tools = toolsOf(all, entry).filter((tool) => tool.seen).length;
  const used = tools > 0 ? `${count(tools, 'tool', 'tools')} used` : timesUsed(seen);
  const usage = seen ? `${used}, ${lastTime(seen.lastUsed)}` : used;
  return [follows ? `Same as ${follows}` : parent && detail, usage].filter(Boolean).join('. ');
}
