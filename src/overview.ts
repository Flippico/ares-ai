import { alertText } from './alertText';
import type { IconName } from './alertText';
import { alertKey } from './activity';
import type { Feature } from './account';
import type { Alert, App, Policy, Skills, Status } from './api';
import { coverage, isActive, namesOf } from './apps';
import { splitTool } from './describe';
import type { Place } from './nav';
import { isOnlyRepair } from './protection';
import { onlyWarns } from './stage';
import { count, lookSummary } from './skills';
import { entriesOf } from './targets';
import type { Entry, GroupId } from './targets';

export interface OverviewRow {
  id: string;
  title: string;
  rule: string;
  // Fits the small window.
  shortRule: string;
  opens: Place;
  icon: IconName | 'none';
  last: string;
  lastDetail?: string;
  lastOpens?: Place;
}

interface Data {
  status: Status;
  policy: Policy;
  skills: Skills;
  alerts: Alert[];
  apps: App[];
  // What the plan leaves out.
  leftOut: Feature[];
}

const PARTLY: [string, string] = ['Checked, with some limits', 'Checked, with limits'];

const WARNING: [string, string] = ['Sent with a warning if they contain sensitive data', 'You get a warning'];

function promptRule({ blocking }: Status, apps: App[]): [string, string] {
  const where = coverage(apps, 'checkPrompts');
  if (where === 'none') return ['Not checked', 'Not checked'];
  if (where === 'some') return PARTLY;
  return blocking && !onlyWarns
    ? ['Blocked if they contain sensitive data', 'Sensitive data is blocked']
    : WARNING;
}

function messageRule({ messages }: Status, apps: App[]): [string, string] {
  const where = coverage(apps, 'checkMessages');
  if (!messages || where === 'none') return ['Not checked', 'Not checked'];
  return where === 'some' ? PARTLY : ['Keys, passwords and known tricks', 'Secrets and known tricks'];
}

function maskRule({ masking }: Status, apps: App[]): [string, string] {
  if (!masking) return ['Not checked', 'Not checked'];
  const where = coverage(apps, 'hideOutput');
  if (onlyWarns) return where === 'none' ? ['Not checked', 'Not checked'] : where === 'some' ? PARTLY : WARNING;
  if (where === 'none') return ['Keys and passwords are not hidden', 'Secrets are not hidden'];
  return where === 'some'
    ? ['Hidden, with some limits', 'Hidden, with limits']
    : ['Keys and passwords are hidden', 'Secrets are hidden'];
}

function skillRule({ enabled, licensed, mode, quiet }: Skills, apps: App[]): [string, string] {
  const where = coverage(apps, 'checkSkills');
  if (!enabled || !licensed || where === 'none') return ['Not checked when they start', 'Not checked'];
  if (where === 'some') return PARTLY;
  if (quiet) return ['Only critical ones are blocked so far', 'Critical ones are blocked'];
  return mode === 'block'
    ? ['New and changed ones are blocked', 'New and changed blocked']
    : ['New and changed ones ask you first', 'New and changed ones ask'];
}

function groupRule(policy: Policy, group: GroupId, entries: Entry[]): [string, string] {
  if (!policy.enabled) return ['Your rules are off', 'Your rules are off'];
  const own = entries.filter((entry) => entry.group === group && entry.hasRule);
  const news = own.find(({ target }) => target.kind === 'new-server')?.choice;
  const named = own.filter(({ target }) => target.kind !== 'new-server');
  const blocked = named.filter(({ choice }) => choice === 'block').length;
  const asks = named.filter(({ choice }) => choice === 'ask').length;
  // A rule for any command also covers the commands that have none.
  const others =
    group === 'commands' ? entries.find(({ key }) => key === 'tool:Bash')?.choice : undefined;

  const long: string[] = [];
  const short: string[] = [];
  const add = (text: string, brief = text) => {
    long.push(text);
    short.push(brief);
  };
  if (blocked > 0) add(`${blocked} blocked`);
  if (asks > 0) add(count(asks, 'asks you first', 'ask you first'), count(asks, 'asks', 'ask'));
  if (news === 'ask') add('new ones ask you first', 'new ones ask');
  if (news === 'block') add('new ones are blocked', 'new blocked');
  if (others === 'ask') add('others ask you first', 'others ask');
  if (others === 'block') add('others are blocked', 'others blocked');
  if (long.length === 0) return ['All allowed', 'All allowed'];
  const sentence = (parts: string[]) => parts.join(', ').replace(/^\w/, (first) => first.toUpperCase());
  return [sentence(long), sentence(short)];
}

const isDenied = ({ action }: Alert) => action === 'denied';
const isContent = ({ action }: Alert) => action === 'masked' || action === 'exposed';

export function overviewRows({ status, policy, skills, alerts, apps, leftOut }: Data) {
  const nameOf = namesOf(apps);
  const active = isActive(apps);
  // Some checks can still run while protection needs repair.
  const last = isOnlyRepair(apps) ? 'May not be checked' : 'Not checked';
  const now = { icon: 'none', last } as const;
  // Old alerts stay in History, so that nothing here looks as if it still worked.
  const inPlan = (each: OverviewRow, feature: Feature): OverviewRow =>
    leftOut.includes(feature)
      ? {
          ...each,
          ...now,
          rule: 'Not in your plan',
          shortRule: 'Not in your plan',
          lastDetail: undefined,
          lastOpens: undefined,
        }
      : each;
  const entries = entriesOf(policy);
  const newestFirst = alerts.toSorted((a, b) => b.at - a.at);

  const row = (
    id: string,
    title: string,
    [long, short]: [string, string],
    opens: Place,
    matches: (alert: Alert) => boolean,
  ): OverviewRow => {
    const about = { id, title, rule: long, shortRule: short, opens };
    if (!active) return { ...about, ...now };
    const alert = newestFirst.find(matches);
    // Without an entry, a row that isn't checked must not look quiet.
    if (!alert && long === 'Not checked') return { ...about, icon: 'none', last: 'Not checked' };
    const text = alert && alertText(alert, nameOf);
    return {
      ...about,
      icon: text?.icon ?? 'dot',
      last: text?.lineTitle ?? 'Nothing in History',
      lastDetail: text?.lineDetail,
      lastOpens: alert && { page: 'activity', history: true, item: alertKey(alert.id) },
    };
  };
  const group = (id: GroupId, title: string, opens: Place['page'], matches: (alert: Alert) => boolean) =>
    row(id, title, groupRule(policy, id, entries), { page: opens }, (each) => isDenied(each) && matches(each));

  const sees = [
    row('prompts', 'Your prompts', promptRule(status, apps), { page: 'settings', item: 'prompts' }, (each) =>
      each.source.kind === 'prompt',
    ),
    row('read-files', 'Files', maskRule(status, apps), { page: 'settings', item: 'files' }, (each) =>
      each.source.kind === 'file' && isContent(each),
    ),
    row('output', 'Command output', maskRule(status, apps), { page: 'settings', item: 'files' }, (each) =>
      (each.source.kind === 'command' || each.source.kind === 'tool') && isContent(each),
    ),
    row(
      'messages',
      'Messages between agents',
      messageRule(status, apps),
      { page: 'settings', item: 'messages' },
      (each) => each.source.kind === 'message',
    ),
  ] as const;
  const uses = [
    {
      ...row('skills', 'Skills', skillRule(skills, apps), { page: 'skills' }, () => false),
      ...(active && !skills.licensed && now),
      ...(active && skills.licensed && {
        icon: skills.enabled && coverage(apps, 'checkSkills') !== 'none' ? ('check' as const) : ('dot' as const),
        last: lookSummary(skills.skills),
        lastDetail: `${count(skills.skills.length, 'skill', 'skills')} on this Mac`,
      }),
    },
    group('commands', 'Commands', 'commands', ({ source }) => source.kind === 'command'),
    group('files', 'Folders', 'files', ({ source }) => source.kind === 'file'),
    group('services', 'Connected services', 'services', ({ source }) =>
      source.kind === 'tool' && splitTool(source.name) !== undefined,
    ),
    group('tools', 'Other actions', 'tools', ({ source }) =>
      source.kind === 'tool' && splitTool(source.name) === undefined,
    ),
  ] as const;
  const [prompts, files, output, messages] = sees;
  const [skillRow, ...groups] = uses;
  return {
    sees: [
      inPlan(prompts, 'prompt_check'),
      inPlan(files, 'masking'),
      inPlan(output, 'masking'),
      inPlan(messages, 'prompt_check'),
    ],
    uses: [inPlan(skillRow, 'skill_scanner'), ...groups],
  };
}
