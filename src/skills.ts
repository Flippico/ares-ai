import type { Approval, SkillSeverity, SkillSource, SkillSummary } from './api';

const numbers = new Intl.NumberFormat();
export const count = (value: number, one: string, many: string) =>
  `${numbers.format(value)} ${value === 1 ? one : many}`;

// Characters that are invisible or change the reading direction must not alter how a text looks.
const INVISIBLE =
  /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F-\u009F\u00AD\u061C\u180E\u200B\u200E\u200F\u2028-\u202E\u2060-\u206F\uFEFF\u{E0000}-\u{E007F}]/gu;
export const visible = (text: string) =>
  text.replace(INVISIBLE, (character) => {
    const code = character.codePointAt(0) ?? 0;
    return `‹U+${code.toString(16).toUpperCase().padStart(4, '0')}›`;
  });

export const isSerious = ({ worst }: SkillSummary) => worst === 'critical' || worst === 'high';

// The order in the list. From 2 on the skill needs a look, 1 is new with nothing serious found.
// An approval accepts what was found.
function urgency(skill: SkillSummary) {
  if (skill.state === 'approved' || skill.turnedOff) return 0;
  if (skill.worst === 'critical') return 4;
  if (skill.worst === 'high') return 3;
  if (skill.state === 'changed') return 2;
  return skill.state === 'new' ? 1 : 0;
}

export const needsLook = (skill: SkillSummary) => urgency(skill) > 1;
export const isOnlyNew = (skill: SkillSummary) => urgency(skill) === 1;

export function lookSummary(skills: SkillSummary[]) {
  const looks = skills.filter(needsLook).length;
  return looks === 0 ? 'No skill needs a look' : count(looks, 'skill needs a look', 'skills need a look');
}

export function sourceTitle({ kind, label }: SkillSource) {
  const name = visible(label);
  switch (kind) {
    case 'personal':
      return name || 'Your own skills';
    case 'project':
      return name ? `Project ${name}` : 'Project skills';
    case 'plugin':
      return name ? `Plugin ${name}` : 'Plugin skills';
    case 'synced':
      return 'Synced from claude.ai';
    case 'command':
      return name ? `Command files in ${name}` : 'Your own command files';
  }
}

export interface SkillGroup {
  key: string;
  title: string;
  skills: SkillSummary[];
  looks: number;
  onlyNew: number;
}

export type Urgencies = Map<string, number>;

const kinds: SkillSource['kind'][] = ['personal', 'project', 'synced', 'command', 'plugin'];

// A skill moves up when something new is found, but not down when it is approved,
// so the list stays where it is while someone works through it.
export function groupSkills(skills: SkillSummary[], urgencies: Urgencies): SkillGroup[] {
  const groups = new Map<string, SkillGroup & { source: SkillSource; top: number }>();
  for (const skill of skills) {
    const now = urgency(skill);
    const highest = Math.max(now, urgencies.get(skill.id) ?? 0);
    urgencies.set(skill.id, highest);
    const { source } = skill;
    const key = `${source.kind}:${source.label}`;
    let group = groups.get(key);
    if (!group) {
      group = { key, title: sourceTitle(source), skills: [], looks: 0, onlyNew: 0, source, top: 0 };
      groups.set(key, group);
    }
    group.skills.push(skill);
    group.top = Math.max(group.top, highest);
    if (needsLook(skill)) group.looks++;
    if (isOnlyNew(skill)) group.onlyNew++;
  }
  const rank = ({ id }: SkillSummary) => urgencies.get(id) ?? 0;
  for (const group of groups.values()) {
    group.skills.sort((a, b) => rank(b) - rank(a) || a.name.localeCompare(b.name));
  }
  return [...groups.values()].sort(
    (a, b) =>
      b.top - a.top ||
      kinds.indexOf(a.source.kind) - kinds.indexOf(b.source.kind) ||
      a.title.localeCompare(b.title),
  );
}

// Never covers a changed skill: a bad update would arrive that way, so each one is approved on its own page.
export const approvalsFor = (skills: SkillSummary[]): Approval[] =>
  skills.flatMap((skill) =>
    isOnlyNew(skill) && skill.checksum !== null
      ? [{ id: skill.id, checksum: skill.checksum }]
      : [],
  );

// The question before many skills are approved, and what the approval doesn't cover.
export function bulkApproval(amount: number, skills: SkillSummary[]) {
  const looks = skills.filter(needsLook);
  const changed = looks.filter(({ state }) => state === 'changed').length;
  const serious = looks.length - changed;
  const what = count(amount, 'skill', 'skills');
  const lines = [
    amount === 1
      ? 'You accept it as it is now. It starts without a warning until one of its files changes.'
      : 'You accept them as they are now. They start without a warning until one of their files changes.',
  ];
  if (looks.length > 0) {
    const parts: string[] = [];
    if (changed > 0) parts.push(count(changed, 'changed skill', 'changed skills'));
    if (serious > 0) {
      const number = changed > 0 ? numbers.format(serious) : count(serious, 'skill', 'skills');
      parts.push(`${number} with critical or high findings`);
    }
    const them = looks.length === 1 ? 'it' : 'them';
    lines.push(`Left out: ${parts.join(' and ')}. Open ${them} to decide.`);
  }
  return { title: `Approve ${what}?`, confirm: `Approve ${what}`, lines };
}

export const severities = {
  critical: { label: 'Critical', variant: 'danger' },
  high: { label: 'High', variant: 'danger' },
  medium: { label: 'Medium', variant: 'warning' },
  info: { label: 'Info', variant: 'neutral' },
} as const satisfies Record<SkillSeverity, { label: string; variant: string }>;

const states = {
  approved: 'Approved',
  new: 'New',
  changed: 'Changed',
  unchecked: 'Can’t check',
} as const satisfies Record<SkillSummary['state'], string>;

// The one word that matters most, and the rest as a detail.
export function skillLabels(skill: SkillSummary) {
  const { worst, state, findingCount, turnedOff } = skill;
  const details: string[] = [];
  let tag: { label: string; tone: 'danger' | 'warning' | 'neutral' };
  if (needsLook(skill) && isSerious(skill) && worst) {
    tag = { label: severities[worst].label, tone: 'danger' };
    if (state !== 'changed') details.push(states[state]);
    else if (skill.onlyNewFindings) details.push('Something new was found since you approved it');
    else details.push(skill.onlyNewFindings === false ? 'Changed' : 'Not as you approved it');
  } else if (turnedOff) {
    tag = { label: 'Turned off', tone: 'neutral' };
    details.push(states[state]);
  } else {
    tag = { label: states[state], tone: state === 'changed' ? 'warning' : 'neutral' };
  }
  if (worst === 'info') details.push(count(findingCount, 'note', 'notes'));
  else if (worst) {
    const found = count(findingCount, 'finding', 'findings');
    details.push(tag.tone === 'danger' ? found : `${found}, worst ${worst}`);
  } else if (state !== 'unchecked') details.push('Nothing found');
  return { tag, detail: details.join(' · ') };
}
