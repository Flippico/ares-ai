import type { IconName } from './alertText';
import type { Approval, SkillRating, Skills, SkillSeverity, SkillSource, SkillSummary } from './api';

const numbers = new Intl.NumberFormat();
export const formatNumber = (value: number) => numbers.format(value);
export const count = (value: number, one: string, many: string) =>
  `${numbers.format(value)} ${value === 1 ? one : many}`;

// Characters that are invisible or change the reading direction must not alter how a text looks.
const INVISIBLE =
  /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F-\u009F\u00AD\u034F\u061C\u115F\u1160\u180E\u200B\u200E\u200F\u2028-\u202E\u2060-\u206F\u3164\uFEFF\uFFA0\uFFF9-\uFFFB\u{E0000}-\u{E01EF}]/gu;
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
  // The service decides what is safe, so other findings don't ask for a look. With a high one,
  // the skill is not approved together with those where nothing serious was found.
  if (skill.trusted) return skill.state === 'new' && skill.worst !== 'high' ? 1 : 0;
  if (skill.worst === 'high') return 3;
  if (skill.state === 'changed') return 2;
  return skill.state === 'new' ? 1 : 0;
}

// Whether a skill that needs a look can't start. `isChecking`: skills are checked when they start.
export const isHeld = ({ worst }: SkillSummary, { mode, quiet }: Skills, isChecking: boolean) =>
  isChecking && (worst === 'critical' || (mode === 'block' && !quiet));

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

export const worstFirst = (skills: SkillSummary[]) =>
  skills.toSorted((a, b) => urgency(b) - urgency(a) || a.name.localeCompare(b.name));

export interface SkillGroup {
  key: string;
  title: string;
  isOwn: boolean;
  size: number;
  // Without those that need a look, which have a place of their own.
  skills: SkillSummary[];
}

const kinds: SkillSource['kind'][] = ['personal', 'project', 'synced', 'command', 'plugin'];

export function groupSkills(skills: SkillSummary[]): SkillGroup[] {
  const groups = new Map<string, SkillGroup & { source: SkillSource }>();
  for (const skill of skills) {
    const { source } = skill;
    const key = `${source.kind}:${source.label}`;
    let group = groups.get(key);
    if (!group) {
      const isOwn = source.kind === 'personal' && !source.label;
      group = { key, title: sourceTitle(source), isOwn, size: 0, skills: [], source };
      groups.set(key, group);
    }
    group.size++;
    if (!needsLook(skill)) group.skills.push(skill);
  }
  for (const group of groups.values()) group.skills.sort((a, b) => a.name.localeCompare(b.name));
  return [...groups.values()].sort(
    (a, b) =>
      kinds.indexOf(a.source.kind) - kinds.indexOf(b.source.kind) || a.title.localeCompare(b.title),
  );
}

// Never covers a changed skill: a bad update would arrive that way, so each one is approved on its own page.
export const approvalsFor = (skills: SkillSummary[]): Approval[] =>
  skills.flatMap((skill) =>
    isOnlyNew(skill) && skill.checksum !== null
      ? [{ id: skill.id, checksum: skill.checksum }]
      : [],
  );

export interface FoundRow {
  severity?: SkillSeverity;
  text: string;
  amount?: string;
}

// The question before many skills are approved, and what the approval doesn't cover.
export function bulkApproval(skills: SkillSummary[]) {
  const covered = skills.filter((skill) => isOnlyNew(skill) && skill.checksum !== null);
  const amount = (value: number) => count(value, 'skill', 'skills');
  const medium = covered.filter(({ worst }) => worst === 'medium').length;
  const rows: FoundRow[] = [];
  if (medium > 0) rows.push({ severity: 'medium', text: 'With medium findings', amount: amount(medium) });
  if (covered.length > medium) {
    rows.push({ text: 'Nothing found, or notes only', amount: amount(covered.length - medium) });
  }

  const looks = skills.filter(needsLook);
  const changed = looks.filter(({ state }) => state === 'changed').length;
  const serious = looks.length - changed;
  const parts: string[] = [];
  if (changed > 0) parts.push(count(changed, 'changed skill', 'changed skills'));
  if (serious > 0) {
    parts.push(`${changed > 0 ? numbers.format(serious) : amount(serious)} with critical or high findings`);
  }
  const leftOut =
    parts.length > 0 && `Left out: ${parts.join(' and ')}. Open ${looks.length === 1 ? 'it' : 'them'} to decide.`;
  const unchecked = skills.filter((skill) => skill.state === 'unchecked' && !needsLook(skill) && !skill.turnedOff).length;
  const isOne = covered.length === 1;
  return {
    title: `Approve ${amount(covered.length)}?`,
    confirm: `Approve ${amount(covered.length)}`,
    lines: [
      isOne
        ? 'You accept it as it is now, with what was found:'
        : 'You accept them as they are now, with what was found:',
    ],
    rows,
    notes: [
      isOne
        ? 'It starts without a warning until one of its files changes.'
        : 'They start without a warning until one of their files changes.',
      ...(leftOut ? [leftOut] : []),
      ...(unchecked > 0
        ? [
            `${count(unchecked, 'skill', 'skills')} can’t be checked, so ${unchecked === 1 ? 'it' : 'they'} can’t be approved.`,
          ]
        : []),
    ],
  };
}

export const severities = {
  critical: { label: 'Critical', variant: 'danger', icon: 'stop' },
  high: { label: 'High', variant: 'danger', icon: 'stop-outline' },
  medium: { label: 'Medium', variant: 'warning', icon: 'warning' },
  info: { label: 'Info', variant: 'neutral', icon: 'info' },
} as const satisfies Record<SkillSeverity, { label: string; variant: string; icon: IconName }>;

export const ratings = {
  malicious: { label: 'Malicious', variant: 'danger', icon: 'stop' },
  suspicious: { label: 'Suspicious', variant: 'warning', icon: 'warning' },
  safe: { label: 'Safe', variant: 'success', icon: 'check' },
} as const satisfies Record<SkillRating['level'], { label: string; variant: string; icon: IconName }>;

export function skillIcon(skill: SkillSummary): IconName {
  if (skill.worst === 'critical') return 'stop';
  return isSerious(skill) ? 'stop-outline' : 'warning-outline';
}

const states = {
  approved: 'Approved',
  new: 'New',
  changed: 'Changed',
  unchecked: 'Can’t check',
} as const satisfies Record<SkillSummary['state'], string>;

function foundText({ worst, findingCount, state }: SkillSummary) {
  if (!worst) return state === 'unchecked' ? '' : 'nothing found';
  if (worst === 'info') return count(findingCount, 'note', 'notes');
  // Only the worst severity is known for the whole list.
  return findingCount === 1 ? `1 ${worst} finding` : `${findingCount} findings, worst ${worst}`;
}

// How many others trust exactly this version.
export const approvedText = ({ approvedBy }: SkillSummary) =>
  approvedBy ? `approved by ${count(approvedBy, 'user', 'users')}` : '';

// "New, 1 critical finding".
export function skillDetail(skill: SkillSummary) {
  const state = skill.turnedOff
    ? 'Turned off'
    : skill.onlyNewFindings
      ? 'Something new found'
      : states[skill.state];
  return [state, foundText(skill), approvedText(skill)].filter(Boolean).join(', ');
}
