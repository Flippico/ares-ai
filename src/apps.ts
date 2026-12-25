import type { Abilities, App, AppId, Skills, SkillSummary } from './api';

export type NameOf = (id: AppId) => string;
export const namesOf =
  (apps: App[] = []): NameOf =>
  (id) =>
    apps.find((app) => app.id === id)?.name ?? 'An AI tool';

const list = new Intl.ListFormat('en-GB', { type: 'conjunction' });
export const inWords = (names: string[]) => list.format(names);
const listed = (apps: App[]) => inWords(apps.map(({ name }) => name));

export type Problem = 'unreadable' | 'approval' | 'repair' | 'hooks';

// What keeps an app from being protected, although it was not turned off.
export function problemOf({ found, error, protection, hooksDisabled }: App): Problem | undefined {
  if (!found) return undefined;
  if (error !== null) return 'unreadable';
  if (protection === 'needs-approval') return 'approval';
  if (protection === 'broken') return 'repair';
  return protection === 'on' && hooksDisabled ? 'hooks' : undefined;
}

export const isWorking = (app: App) =>
  app.found && app.protection === 'on' && problemOf(app) === undefined;
export const isOff = (app: App) =>
  app.found && app.protection === 'off' && problemOf(app) === undefined;
export const isActive = (apps?: App[]) => apps?.some(isWorking) ?? false;

// How the user approves the checks in an app that asks for it.
export const approvalCommand: Partial<Record<AppId, string>> = { codex: '/hooks' };

export interface ProblemText {
  badge: string;
  title: string;
  // For the list.
  short: string;
  text: string;
  steps: string[];
}

export function problemText(app: App, problem: Problem): ProblemText {
  const { id, name, error } = app;
  switch (problem) {
    case 'approval': {
      const command = approvalCommand[id];
      return {
        badge: 'Needs approval',
        title: `${name} needs your approval`,
        short: `Needs your approval in ${name}`,
        text: `${name} runs the Ares AI checks only after you approve them. Until then, nothing is checked in ${name}.`,
        steps: [
          `Open ${name} on this Mac.`,
          `${command ? `Type ${command} and approve` : 'Approve'} the checks from Ares AI.`,
        ],
      };
    }
    case 'repair':
      return {
        badge: 'Needs repair',
        title: `${name} needs repair`,
        short: 'Needs repair',
        text: `Some or all checks aren’t running in ${name}.`,
        steps: [],
      };
    case 'hooks':
      return {
        badge: 'Needs you',
        title: `Hooks are turned off in ${name}`,
        short: 'Hooks are turned off',
        text: `Ares AI uses hooks for its checks. They are turned off in the settings of ${name}, so nothing is checked there.`,
        steps: [`Turn hooks on again in the settings of ${name}.`, 'Come back here and check again.'],
      };
    case 'unreadable':
      return {
        badge: 'Needs you',
        title: `Can’t read the settings of ${name}`,
        short: 'Can’t read its settings',
        text: `${error ?? ''} Ares AI can’t tell if its checks run in ${name}.`.trim(),
        steps: ['Correct the settings file, or restore an older copy.', 'Come back here and check again.'],
      };
  }
}

// Whether something works in all of the protected apps. An app without an answer doesn't count.
export function coverage(apps: App[], ability: keyof Abilities) {
  const answers = apps.filter(isWorking).map(({ can }) => can[ability]);
  const known = answers.filter((answer) => answer !== undefined);
  if (known.every((answer) => answer === 'yes')) return 'all';
  return known.every((answer) => answer === 'no') ? 'none' : 'some';
}

const inUse = (apps: App[]) => apps.filter((app) => app.found && app.protection !== 'off');
const withAnswer = (apps: App[], ability: keyof Abilities, answer: 'partly' | 'no') =>
  apps.filter(({ can }) => can[ability] === answer);
const sentences = (parts: (string | false)[]) => parts.filter(Boolean).join(' ');

// What "Ask me" means in the apps that can't ask.
export function askNote(all: App[] = [], what = 'the call') {
  const apps = inUse(all);
  const never = withAnswer(apps, 'ask', 'no');
  const sometimes = withAnswer(apps, 'ask', 'partly');
  return sentences([
    never.length > 0 && `${listed(never)} can’t ask, so Ares AI blocks ${what} there.`,
    sometimes.length > 0 && `Some calls in ${listed(sometimes)} can’t ask, so Ares AI blocks those.`,
  ]);
}

// Where a skill can't be stopped when it starts.
export function skillNote(all: App[] = []) {
  const apps = inUse(all);
  const never = withAnswer(apps, 'checkSkills', 'no');
  const sometimes = withAnswer(apps, 'checkSkills', 'partly');
  return sentences([
    never.length > 0 && `Ares AI can’t stop a skill in ${listed(never)}.`,
    sometimes.length > 0 && `In ${listed(sometimes)} it can only in some cases.`,
  ]);
}

export function hidingNote(all: App[] = []) {
  const apps = inUse(all);
  const never = withAnswer(apps, 'hideOutput', 'no');
  const sometimes = withAnswer(apps, 'hideOutput', 'partly');
  return sentences([
    never.length > 0 && `${listed(never)} can see the values.`,
    sometimes.length > 0 && `In ${listed(sometimes)} they are hidden only in some kinds of output.`,
  ]);
}

// Whether Ares AI can stop this skill in at least one app that loads it.
export const canStop = (apps: App[] | undefined, skills: Skills | undefined, { source }: SkillSummary) =>
  skills?.enabled === true &&
  (apps?.some((app) => isWorking(app) && source.apps.includes(app.id) && app.can.checkSkills !== 'no') ??
    false);

export const ofSkill = (apps: App[] | undefined, { source }: SkillSummary) =>
  apps?.filter(({ id }) => source.apps.includes(id)) ?? [];
