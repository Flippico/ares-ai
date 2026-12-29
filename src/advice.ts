import { isCredential, nounOf, sourceName, whatWasFound } from './alertText';
import type { Alert, App, AppId, Choice, Finding } from './api';
import { askNote, codexNote, isWorking, skillNote } from './apps';
import type { NameOf } from './apps';
import { isUnchecked, readable, splitTool } from './describe';
import { skillReasonText } from './rules';
import { toolUse } from './targets';
import { visible } from './skills';
import type { Entry } from './targets';
import { onlyWarns } from './stage';

const sites = new Map([
  ['aws-access-key', 'AWS'],
  ['aws-secret-key', 'AWS'],
  ['github-token', 'GitHub'],
  ['gitlab-token', 'GitLab'],
  ['slack-token', 'Slack'],
  ['slack-webhook', 'Slack'],
  ['openai-key', 'OpenAI'],
  ['anthropic-key', 'Anthropic'],
  ['google-api-key', 'Google'],
  ['stripe-key', 'Stripe'],
  ['npm-token', 'npm'],
  ['onepassword-token', '1Password'],
]);

// What to do about a value that the AI has seen. With `app`, the user has said that it is real.
export function stepsFor(findings: Finding[], app?: string) {
  const steps = new Set<string>();
  const add = (real: string, unsure: string) => steps.add(app === undefined ? unsure : real);
  for (const finding of findings) {
    const site = sites.get(finding.kind);
    const word = nounOf(finding).endsWith('token') ? 'token' : 'key';
    if (!isCredential(finding)) {
      add(
        `Start a new conversation in ${app}. The old one is sent to the AI again with each message.`,
        'If it’s real, start a new conversation, so that it isn’t sent again.',
      );
    } else if (finding.kind === 'slack-webhook') {
      add(
        'Create a new webhook on Slack and delete this one.',
        'If it’s a real webhook, create a new one on Slack and delete this one.',
      );
    } else if (site) {
      add(
        `Create a new ${word} on ${site} and delete this one.`,
        `If it’s a real ${word}, create a new one on ${site} and delete this one.`,
      );
    } else {
      add(`Replace ${nounOf(finding).replace(/^an? /, 'the ')} where it is used.`, 'If it’s real, replace it where it is used.');
    }
  }
  return [...steps];
}

// One button for each site, only for the kinds that have a page.
export function tokenLinks(findings: Finding[], pages: string[]) {
  const links = new Map<string, string>();
  for (const { kind } of findings) {
    const site = sites.get(kind);
    if (site && pages.includes(kind) && !links.has(site)) links.set(site, kind);
  }
  return [...links].map(([site, kind]) => ({ site, kind }));
}

// Kimi Code and opencode can use another one.
const providers: Partial<Record<AppId, string>> = {
  claude: 'Anthropic',
  codex: 'OpenAI',
  gemini: 'Google',
  copilot: 'GitHub',
};
export const providerOf = (app: AppId) => providers[app] ?? 'its AI provider';

// The others can only say it in Ares AI.
const showsWarnings = (app: AppId) => app !== 'opencode' && app !== 'copilot';

export function explain(alert: Alert, nameOf: NameOf) {
  const app = nameOf(alert.app);
  const { action, source, findings, done, skillReason } = alert;
  const isOne = findings.length === 1;
  const place =
    source.kind === 'file'
      ? `in a file that ${app} read`
      : source.kind === 'command'
        ? 'in the output of a command'
        : source.kind === 'tool'
          ? 'in the result of an action'
          : 'in your prompt';
  if (isUnchecked(alert)) {
    return `It was too large or not readable, so Ares AI doesn’t know what ${app} got.`;
  }
  switch (action) {
    case 'exposed': {
      const text = isOne
        ? `It was ${place}. ${app} has read it and sends it to ${providerOf(alert.app)}.`
        : `They were ${place}. ${app} has read them and sends them to ${providerOf(alert.app)}.`;
      const reason = onlyWarns || findings.some(isCredential)
        ? ''
        : ' Ares AI only reports personal data. It doesn’t hide it.';
      return `${text}${reason}${done ? ' You marked this as done.' : ''}`;
    }
    case 'masked':
      return isOne
        ? `It was ${place}. ${app} saw a placeholder and not the value.`
        : `They were ${place}. ${app} saw placeholders and not the values.`;
    case 'blocked':
      return `The prompt contained ${whatWasFound(findings)}, so ${
        alert.app === 'copilot' ? 'Copilot got a note instead of it' : 'it was not sent to the AI'
      }.`;
    case 'warned':
      return `The prompt contained ${whatWasFound(findings)}. It was sent to ${providerOf(alert.app)}. ${
        showsWarnings(alert.app) ? `${app} showed you a warning.` : `${app} can’t show warnings, so you see this only here.`
      }`;
    case 'denied':
      return source.kind === 'command'
        ? 'Your rule doesn’t allow this command, so it did not run.'
        : source.kind === 'file'
          ? `Your rule doesn’t allow this file or its folder, so ${app} could not use it.`
          : source.kind === 'skill'
            ? 'Your rule doesn’t allow this skill, so it did not start.'
            : `Your rule doesn’t allow this action, so ${app} could not use it.`;
    case 'asked': {
      const why = skillReason ? skillReasonText(skillReason) : 'Your rules say to ask you first.';
      return `${why} ${app} waited for your answer. Ares AI doesn’t know what you chose.`;
    }
    case 'skill-blocked':
    case 'skill-warned':
      return skillReason ? skillReasonText(skillReason) : 'Look at the skill before you use it.';
  }
}

type Subject = Pick<Entry, 'target' | 'builtIn'>;

const keyFolders = new Set(['~/.ssh', '~/.aws', '~/.gnupg', '~/.kube']);
// Apart from the key folders, the paths set by Ares AI are only about changes.
const isChangesOnly = ({ target, builtIn }: Subject) =>
  target.kind === 'path' && builtIn && !keyFolders.has(target.name);
// A name with a dot inside may be a file or a folder.
const isFolder = (path: string) => !/[^/]\.[^./]+$/.test(path);
const fileTools = new Set(['Read', 'Edit', 'MultiEdit', 'Write', 'NotebookEdit', 'Glob', 'Grep']);

function usesOf(subject: Subject) {
  const { kind, name: raw } = subject.target;
  const name = visible(raw);
  const object = sourceName({ kind: kind === 'tool' ? 'tool' : 'command', name: raw });
  switch (kind) {
    case 'command':
      return `runs ${object}`;
    case 'path': {
      const verb = isChangesOnly(subject) ? 'changes' : 'opens or changes';
      if (name.startsWith('**/')) return `${verb} ${name.slice(3)} in any folder`;
      return `${verb} ${isFolder(name) ? 'files in ' : ''}${name}`;
    }
    case 'skill':
      return `starts ${object}`;
    case 'new-server':
      return 'uses a new service';
    case 'server':
      return `uses ${readable(name)}`;
    case 'tool':
      return toolUse(raw) ?? `uses ${object}`;
  }
}
export const whenUsed = (subject: Subject) => `When an AI tool ${usesOf(subject)}`;
export const nextTime = (subject: Subject) => `Next time an AI tool ${usesOf(subject)}`;

export function choiceText(subject: Subject, choice: Choice, apps?: App[]) {
  const { kind } = subject.target;
  const before =
    kind === 'command' ? 'the command runs' : kind === 'skill' ? 'the skill starts' : 'it is used';
  if (choice === 'allow') {
    if (kind === 'skill') {
      const isChecked = apps?.some((app) => isWorking(app) && app.can.checkSkills !== 'no');
      return `Allowed follows the tool’s own permissions.${isChecked ? ' The skill check still counts.' : ''}`;
    }
    return kind === 'command'
      ? `With Ask me, the tool asks you before ${before}. ${askNote(apps)}`.trim()
      : 'Allowed follows the tool’s own permissions. Ares AI adds nothing.';
  }
  if (choice === 'ask') {
    const asks = kind === 'path' ? 'The tool asks you first.' : `The tool asks you before ${before}.`;
    return `${asks} ${askNote(apps)}`.trim();
  }
  switch (kind) {
    case 'command':
      return 'The command does not run, and the tool is told that you don’t allow it.';
    case 'skill':
      return 'The skill does not start, and the tool is told that you don’t allow it.';
    case 'server':
      return 'Nothing from this service runs, and the AI tool is told that you don’t allow it.';
    case 'path':
      return isChangesOnly(subject)
        ? 'The tool can’t change it, and is told that you don’t allow it.'
        : 'The tool can’t open or change it, and is told that you don’t allow it.';
    default:
      return 'The tool can’t use it, and is told that you don’t allow it.';
  }
}

// A limit of the choice that would otherwise surprise.
export function choiceLimit(subject: Subject, choice: Choice, apps?: App[]) {
  const { kind, name } = subject.target;
  if (kind === 'command' && choice !== 'allow') {
    return `A ${choice === 'block' ? 'blocked ' : ''}command can still be started by another program or script.`;
  }
  if (kind === 'path' && choice !== 'allow') {
    const verb = isChangesOnly(subject) ? 'change' : 'open';
    const limit = `A program that the tool starts can still ${verb} ${isFolder(name) ? 'these files' : 'it'}.`;
    return isChangesOnly(subject) ? limit : `${limit} ${codexNote(apps, 'path')}`.trim();
  }
  if (kind === 'skill' && choice !== 'allow') {
    const typed = choice === 'ask' ? 'If you type the skill yourself, you only get a warning. ' : '';
    return `${typed}${skillNote(apps)}`.trim() || undefined;
  }
  if (kind !== 'tool') return undefined;
  if (splitTool(name)) return 'A rule for one action counts more than the rule for its service.';
  if (name === 'WebSearch' && choice !== 'allow') return codexNote(apps, 'search') || undefined;
  if (fileTools.has(name) && choice !== 'block') {
    return 'When your rule for a folder is stricter, that rule counts.';
  }
  return undefined;
}
