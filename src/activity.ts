import { alertText } from './alertText';
import type { IconName } from './alertText';
import type { Alert, Skills, SkillSummary } from './api';
import { isSerious, needsLook, visible } from './skills';

export interface Item {
  id: string;
  icon: IconName;
  title: string;
  detail: string;
  // Missing when nothing says when it happened.
  at?: number;
  alert?: Alert;
  skill?: SkillSummary;
}

export const alertKey = (id: string) => `alert:${id}`;
export const skillKey = (id: string) => `skill:${id}`;

const needsUser = ({ action, findings, done }: Alert) =>
  action === 'exposed' && findings.length > 0 && !done;

const isAboutSkill = ({ action }: Alert) => action === 'skill-blocked' || action === 'skill-warned';

// The worst first, among those without a time.
const rank = ({ icon }: Item) => (icon === 'stop' ? 0 : icon === 'stop-outline' ? 1 : 2);

function skillText(skill: SkillSummary, isBlocked: boolean) {
  const { state, worst, onlyNewFindings } = skill;
  const name = visible(skill.name);
  const finding = isSerious(skill) ? `a ${worst} finding` : '';
  const kind = onlyNewFindings
    ? 'Skill with something new'
    : { new: 'New skill', changed: 'Changed skill', unchecked: 'Skill that can’t be checked', approved: 'Skill' }[state];
  const detail = worst === 'critical' ? `Skill with ${finding}` : finding ? `${kind} with ${finding}` : kind;
  if (isBlocked) return { title: `${name} is blocked`, detail };
  if (state === 'changed' && !onlyNewFindings) return { title: `${name} has changed`, detail };
  return { title: `${name} needs a look`, detail };
}

// `isChecking` says whether skills are really checked when they start.
export function activityOf(alerts: Alert[], skills: Skills | undefined, isChecking: boolean) {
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
    const { icon, title, detail } = alertText(alert);
    const item = { id: alertKey(alert.id), icon, title, detail, at: alert.at, alert };
    (needsUser(alert) ? needs : history).push(item);
  }
  for (const skill of looks) {
    const isBlocked = isChecking && (skill.worst === 'critical' || (skills?.mode === 'block' && !skills.quiet));
    needs.push({
      id: skillKey(skill.id),
      icon: skill.worst === 'critical' ? 'stop' : isSerious(skill) ? 'stop-outline' : 'warning-outline',
      ...skillText(skill, isBlocked),
      // Two skills can share a name, and an alert doesn't say which one it was about.
      at: names.get(skill.name) === 1 ? lastAlert.get(skill.name) : undefined,
      skill,
    });
  }
  const newestFirst = (a: Item, b: Item) => (b.at ?? 0) - (a.at ?? 0) || rank(a) - rank(b) || a.title.localeCompare(b.title);
  return { needs: needs.sort(newestFirst), history: history.sort(newestFirst) };
}
