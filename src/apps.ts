import type { Abilities, App, AppId, Product, Skills, SkillSummary } from './api';
import { onlyWarns } from './stage';

export type NameOf = (id: AppId) => string;
export const namesOf =
  (apps: App[] = []): NameOf =>
  (id) =>
    apps.find((app) => app.id === id)?.name ?? 'An AI tool';

const list = new Intl.ListFormat('en-GB', { type: 'conjunction' });
export const inWords = (names: string[]) => list.format(names);
const listed = (apps: App[]) => inWords(apps.map(({ name }) => name));

export type Problem = 'unreadable' | 'approval' | 'repair' | 'hooks' | 'old';

// What keeps an app from being protected, although it was not turned off.
export function problemOf({ found, error, protection, hooksDisabled, hooksManaged, isPaused }: App): Problem | undefined {
  // While the license stops everything, nothing here would help. A company's rules are no problem
  // that the user could solve.
  if (!found || isPaused || hooksManaged) return undefined;
  if (protection === 'off') return undefined;
  if (protection === 'broken') return error === null ? 'repair' : 'unreadable';
  if (protection === 'too-old') return 'old';
  if (hooksDisabled) return 'hooks';
  return protection === 'needs-approval' ? 'approval' : undefined;
}

// Whether protection can't be turned on because of the version.
export const isTooOld = ({ protection, version, oldestVersion }: App) =>
  protection === 'too-old' ||
  (version !== null &&
    oldestVersion !== null &&
    version.localeCompare(oldestVersion, 'en', { numeric: true }) < 0);

// Turning it on would change nothing, or fail.
export const isLockedOut = (app: App) => app.hooksManaged || isTooOld(app);

// Only the CLI of Copilot has a version that Ares AI knows.
const versioned = ({ id, name }: App) => (id === 'copilot' ? 'Copilot CLI' : name);

// Its folder is there, but neither of its products was found.
export const isWithoutProduct = ({ id, products }: App) => id === 'copilot' && products.length === 0;

const products: Record<Product, string> = { cli: 'Copilot CLI', vscode: 'VS Code' };

// Which products of an app are on this Mac, where there are several.
export function productText(app: App) {
  if (app.id !== 'copilot') return '';
  const [first, ...others] = app.products;
  if (!first) return '';
  if (first === 'vscode') return 'On this Mac: VS Code, which has Copilot built in.';
  return `On this Mac: ${inWords([first, ...others].map((each) => products[each]))}.`;
}

export const updateText = (app: App) => {
  const { version, oldestVersion } = app;
  return `Ares AI needs ${versioned(app)} ${oldestVersion ?? ''} or newer. This Mac has ${version ?? 'an older version'}.`;
};

export const isOnlyInTrusted = ({ limits }: App) => limits.includes('trusted-folders-only');

export const isWorking = (app: App) =>
  app.found &&
  !app.isPaused &&
  !app.hooksManaged &&
  app.protection === 'on' &&
  problemOf(app) === undefined;
export const isOff = (app: App) =>
  app.found && (app.hooksManaged || app.protection === 'off') && problemOf(app) === undefined;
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
  const { id, name, error, errorKind, oldestVersion } = app;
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
        text: `Some or all Ares AI checks are missing or out of date in the settings of ${name}. What ${name} does may not be checked.`,
        steps: [],
      };
    case 'old':
      return {
        badge: 'Needs update',
        title: `${versioned(app)} is too old`,
        short: `${id === 'copilot' ? 'Copilot CLI needs' : 'Needs'} ${oldestVersion ?? 'a newer version'}${oldestVersion ? ' or newer' : ''}`,
        text:
          id === 'kimi'
            ? `Ares AI needs ${name} ${oldestVersion ?? ''} or newer. Until you update it, ${onlyWarns ? 'checks may not work' : `Ares AI can’t hide keys and passwords from ${name}`}.`
            : id === 'copilot'
              ? `${updateText(app)} Checks may not work until you update it.${
                  app.products.includes('vscode') ? ' For VS Code, the oldest version that works isn’t known.' : ''
                }`
              : 'This version isn’t supported. Checks may not work until you update it.',
        steps: [
          `Update ${versioned(app)}${oldestVersion ? ` to version ${oldestVersion} or newer` : ''}.`,
          'Come back here and check again.',
        ],
      };
    case 'hooks': {
      const isPlugin = id === 'opencode';
      const what = isPlugin ? 'The Ares AI plugin is' : 'Hooks are';
      return {
        badge: 'Needs you',
        title: `${what} switched off in ${name}`,
        short: `${what} switched off`,
        text: isPlugin
          ? `Ares AI needs its plugin for the checks. While it is off, nothing is checked in ${name}.`
          : `Ares AI needs hooks for its checks. While they are off, nothing is checked in ${name}.`,
        steps: [
          id === 'claude' || id === 'copilot'
            ? `Remove disableAllHooks from the settings of ${name}.`
            : `Turn ${isPlugin ? 'the plugin' : 'hooks'} on again in the settings of ${name}.`,
          'Come back here and check again.',
        ],
      };
    }
    case 'unreadable':
      return {
        badge: 'Needs you',
        ...(errorKind === 'damaged'
          ? {
              title: `The settings file of ${name} is damaged`,
              short: 'Settings file is damaged',
              text: `Ares AI can’t read it, so it can’t tell if its checks run in ${name}. Ares AI didn’t change the file.`,
            }
          : {
              title: `Can’t read the settings of ${name}`,
              short: 'Can’t read its settings',
              text: `${error ?? ''} Ares AI can’t tell if its checks run in ${name}.`.trim(),
            }),
        steps: ['Correct the file, or restore an older copy.', 'Come back here and check again.'],
      };
  }
}

// Whether the settings file is the one to correct.
export const isAboutFile = ({ id }: App, problem: Problem) =>
  problem === 'unreadable' || (problem === 'hooks' && (id === 'claude' || id === 'gemini'));

// Whether something works in all of the protected apps.
export function coverage(apps: App[], ability: keyof Abilities) {
  const answers = apps.filter(isWorking).map(({ can }) => can[ability]);
  if (answers.every((answer) => answer === 'yes')) return 'all';
  return answers.every((answer) => answer === 'no') ? 'none' : 'some';
}

const inUse = (apps: App[]) => apps.filter((app) => app.found && !app.hooksManaged && app.protection !== 'off');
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
    sometimes.length > 0 && `When ${listed(sometimes)} works without you, as in autopilot, nobody can answer, so ${what} is blocked.`,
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
  const isShort = ({ limits }: App) => limits.includes('first-2000-characters');
  const partly = withAnswer(apps, 'hideOutput', 'partly');
  const sometimes = partly.filter((app) => !isShort(app));
  const short = partly.filter(isShort);
  return sentences([
    never.length > 0 && (onlyWarns ? `Not checked in ${listed(never)}.` : `${listed(never)} can see the values.`),
    short.length > 0 &&
      `In ${listed(short)}, Ares AI sees only the first 2,000 characters of each output, so you get no warning about what comes after them.`,
    sometimes.length > 0 &&
      `In ${listed(sometimes)} ${onlyWarns ? 'only a part of the output is checked' : 'they are hidden only in a part of the output'}.`,
  ]);
}

const promptNotes: Partial<Record<AppId, string>> = {
  opencode:
    `opencode doesn’t show warnings, so you see them only in Ares AI.${onlyWarns ? '' : ' A blocked prompt is replaced there by a message that says why.'}`,
  copilot:
    `GitHub Copilot doesn’t show warnings, so you see them only in Ares AI.${onlyWarns ? '' : ' A stopped prompt reaches Copilot only as a note, but the chat still shows your own text.'}`,
};

// Where blocking a prompt works in another way.
export const promptDifferences = (all: App[] = []) =>
  inUse(all).flatMap(({ id, name }) => {
    const text = promptNotes[id];
    return text ? [{ name, text }] : [];
  });

// What a rule doesn't cover in Codex.
export function codexNote(all: App[] = [], what: 'path' | 'search') {
  if (!inUse(all).some(({ id }) => id === 'codex')) return '';
  return what === 'path'
    ? 'Codex reads files with commands, so this rule doesn’t stop it from reading them.'
    : 'The rule doesn’t cover the web search that is built into Codex.';
}

export function trustedNote(all: App[] = [], isAlone = false) {
  const apps = all.filter((app) => isWorking(app) && isOnlyInTrusted(app));
  if (apps.length === 0) return '';
  return isAlone
    ? `${listed(apps)} is protected only in folders that you trust there.`
    : `In ${listed(apps)} this counts only in folders that you trust there.`;
}

// Whether Ares AI can stop this skill in at least one app that loads it.
export const canStop = (apps: App[] | undefined, skills: Skills | undefined, { source }: SkillSummary) =>
  skills?.enabled === true &&
  skills.licensed &&
  (apps?.some((app) => isWorking(app) && source.apps.includes(app.id) && app.can.checkSkills !== 'no') ??
    false);

export const ofSkill = (apps: App[] | undefined, { source }: SkillSummary) =>
  apps?.filter(({ id }) => source.apps.includes(id)) ?? [];
