import { alertText } from './alertText';
import type { IconName } from './alertText';
import type { Account, Alert, App, AppId, Skills, SkillSummary } from './api';
import { canStop, isActive, namesOf, problemOf, problemText } from './apps';
import { isMessage, needsUser as messageNeedsUser } from './messages';
import { isOnlyRepair } from './protection';
import { isHeld, isSerious, needsLook, skillIcon, visible } from './skills';
import { mediumDate } from './when';

export interface Item {
  id: string;
  icon: IconName;
  title: string;
  detail: string;
  // Missing when nothing says when it happened.
  at?: number;
  alert?: Alert;
  skill?: SkillSummary;
  // An app that isn't protected, although it was not turned off.
  app?: App;
  // When protection stops because Ares AI couldn't connect.
  connectBefore?: number;
  // The apps it is about, for the filter.
  apps: AppId[];
}

export const alertKey = (id: string) => `alert:${id}`;
export const skillKey = (id: string) => `skill:${id}`;

// The menu bar counts these by the same rule.
const needsUser = (alert: Alert) =>
  isMessage(alert)
    ? messageNeedsUser(alert)
    : alert.action === 'exposed' && alert.findings.length > 0 && !alert.done;

const isAboutSkill = ({ action, skillReason }: Alert) =>
  action === 'skill-blocked' || action === 'skill-warned' || (action === 'asked' && Boolean(skillReason));

// The worst first, among those without a time.
const rank = ({ icon }: Item) => (icon === 'stop' ? 0 : icon === 'stop-outline' ? 1 : 2);

const skillStates = {
  new: 'new',
  changed: 'changed',
  unchecked: 'can’t be checked',
  approved: 'approved',
} as const satisfies Record<SkillSummary['state'], string>;

function skillText(skill: SkillSummary, isBlocked: boolean, app?: string) {
  const { state, worst, onlyNewFindings } = skill;
  const name = visible(skill.name);
  const why = isSerious(skill)
    ? `${worst} finding`
    : onlyNewFindings
      ? 'something new found'
      : skillStates[state];
  const detail = `${app ? `${app} skill` : 'Skill'}, ${why}`;
  if (isBlocked) return { title: `${name} is blocked`, detail };
  if (state === 'changed' && !onlyNewFindings) return { title: `${name} has changed`, detail };
  return { title: `${name} needs a look`, detail };
}

function appItems(apps: App[]): Item[] {
  if (isOnlyRepair(apps)) return [];
  return apps.flatMap((app) => {
    const problem = problemOf(app);
    if (!problem) return [];
    const isNothing = problem === 'approval' || problem === 'hooks';
    return [
      {
        id: `app:${app.id}`,
        icon: 'warning' as const,
        title: problemText(app, problem).title,
        detail: `${isNothing ? 'Nothing is checked' : 'Checks may not run'} in ${app.name}`,
        app,
        apps: [app.id],
      },
    ];
  });
}

function connectItems(apps: App[], account?: Account): Item[] {
  const connectBefore = account?.connectBefore;
  if (!connectBefore || !isActive(apps)) return [];
  return [
    {
      id: 'connect',
      icon: 'warning',
      title: 'Ares AI needs to connect',
      detail: `By ${mediumDate(connectBefore)}, or protection stops`,
      connectBefore,
      apps: apps.map(({ id }) => id),
    },
  ];
}

export function activityOf(alerts: Alert[], skills?: Skills, apps: App[] = [], account?: Account) {
  const nameOf = namesOf(apps);
  const looks = skills?.skills.filter(needsLook) ?? [];
  const names = new Map<string, number>();
  skills?.skills.forEach(({ name }) => names.set(name, (names.get(name) ?? 0) + 1));
  const looking = new Set(looks.map(({ name }) => name));

  const lastAlert = new Map<string, number>();
  for (const { source, at } of alerts.filter(isAboutSkill)) {
    lastAlert.set(source.name, Math.max(at, lastAlert.get(source.name) ?? 0));
  }

  const needs: Item[] = [];
  const history: Item[] = [];
  for (const alert of alerts) {
    // The skill itself is in the list already.
    if (isAboutSkill(alert) && looking.has(alert.source.name)) continue;
    const { icon, title, detail } = alertText(alert, nameOf);
    const item = { id: alertKey(alert.id), icon, title, detail, at: alert.at, alert, apps: [alert.app] };
    (needsUser(alert) ? needs : history).push(item);
  }
  for (const skill of looks) {
    const isBlocked = skills !== undefined && isHeld(skill, skills, canStop(apps, skills, skill));
    const [app, ...others] = skill.source.apps;
    needs.push({
      id: skillKey(skill.id),
      icon: skillIcon(skill),
      ...skillText(skill, isBlocked, app && others.length === 0 ? nameOf(app) : undefined),
      // Two skills can share a name, and an alert doesn't say which one it was about.
      at: names.get(skill.name) === 1 ? lastAlert.get(skill.name) : undefined,
      skill,
      apps: skill.source.apps,
    });
  }
  const newestFirst = (a: Item, b: Item) => (b.at ?? 0) - (a.at ?? 0) || rank(a) - rank(b) || a.title.localeCompare(b.title);
  return { needs: [...connectItems(apps, account), ...appItems(apps), ...needs.sort(newestFirst)], history: history.sort(newestFirst) };
}
