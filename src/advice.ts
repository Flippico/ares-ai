import { ai } from './ai';
import { isCredential, nounOf, sourceName, whatWasFound } from './alertText';
import type { Alert, Choice, Finding } from './api';
import { isUnchecked, readable, splitTool } from './describe';
import { skillReasonText } from './rules';
import { toolUse } from './targets';
import type { Entry } from './targets';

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

const NEW_CONVERSATION =
  'If it’s real, start a new conversation in Claude Code, so that it isn’t sent again.';

// What to do about a value that Claude has seen.
export function stepsFor(findings: Finding[]) {
  const steps = new Set<string>();
  for (const finding of findings) {
    const site = sites.get(finding.kind);
    const word = nounOf(finding).endsWith('token') ? 'token' : 'key';
    if (!isCredential(finding)) steps.add(NEW_CONVERSATION);
    else if (finding.kind === 'slack-webhook') {
      steps.add('If it’s a real webhook, create a new one on Slack and delete this one.');
    } else if (site) {
      steps.add(`If it’s a real ${word}, create a new one on ${site} and delete this one.`);
    } else steps.add('If it’s real, replace it where it is used.');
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

export function explain(alert: Alert) {
  const { action, source, findings, done, skillReason } = alert;
  const isOne = findings.length === 1;
  const place =
    source.kind === 'file'
      ? 'in a file that Claude read'
      : source.kind === 'command'
        ? 'in the output of a command'
        : source.kind === 'tool'
          ? 'in the result of a tool'
          : 'in your prompt';
  if (isUnchecked(alert)) {
    return 'It was too large or not readable, so nothing in it was hidden from Claude.';
  }
  switch (action) {
    case 'exposed': {
      const text = isOne
        ? `It was ${place} and was not hidden. It is now part of your conversation with Claude.`
        : `They were ${place} and were not hidden. They are now part of your conversation with Claude.`;
      return done ? `${text} You marked this as done.` : text;
    }
    case 'masked':
      return isOne
        ? `It was ${place}. Claude saw a placeholder and not the value.`
        : `They were ${place}. Claude saw placeholders and not the values.`;
    case 'blocked':
      return `The prompt contained ${whatWasFound(findings)}, so it was not sent to Claude.`;
    case 'warned':
      return `The prompt contained ${whatWasFound(findings)}. It was sent to Claude, and Claude Code showed you a warning.`;
    case 'denied':
      return source.kind === 'command'
        ? 'Your rule doesn’t allow this command, so it did not run.'
        : source.kind === 'file'
          ? 'Your rule doesn’t allow this file or its folder, so Claude could not use it.'
          : source.kind === 'skill'
            ? 'Your rule doesn’t allow this skill, so it did not start.'
            : 'Your rule doesn’t allow this tool, so Claude could not use it.';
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
  const { kind, name } = subject.target;
  const object = sourceName({ kind: kind === 'tool' ? 'tool' : 'command', name });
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
      return toolUse(name) ?? `uses ${object}`;
  }
}
export const whenClaude = (subject: Subject) => `When Claude ${usesOf(subject)}`;
export const nextTimeClaude = (subject: Subject) => `Next time Claude ${usesOf(subject)}`;

export function choiceText(subject: Subject, choice: Choice) {
  const { kind } = subject.target;
  const before =
    kind === 'command' ? 'the command runs' : kind === 'skill' ? 'the skill starts' : 'Claude uses it';
  if (choice === 'allow') {
    if (kind === 'skill') {
      return `Allowed follows ${ai.app}’s own permissions. The skill check still counts.`;
    }
    return kind === 'command'
      ? `With Ask me, Claude Code asks you before ${before}.`
      : 'Allowed follows Claude Code’s own permissions. Ares AI adds nothing.';
  }
  if (choice === 'ask') {
    return kind === 'path' ? 'Claude Code asks you first.' : `Claude Code asks you before ${before}.`;
  }
  switch (kind) {
    case 'command':
      return 'The command does not run, and Claude is told that you don’t allow it.';
    case 'skill':
      return 'The skill does not start, and Claude is told that you don’t allow it.';
    case 'server':
      return 'The tools do not run, and Claude is told that you don’t allow it.';
    case 'path':
      return isChangesOnly(subject)
        ? 'Claude can’t change it, and is told that you don’t allow it.'
        : 'Claude can’t open or change it, and is told that you don’t allow it.';
    default:
      return 'Claude can’t use it, and is told that you don’t allow it.';
  }
}

// A limit of the choice that would otherwise surprise.
export function choiceLimit(subject: Subject, choice: Choice) {
  const { kind, name } = subject.target;
  if (kind === 'command' && choice !== 'allow') {
    return `A ${choice === 'block' ? 'blocked ' : ''}command can still be started by another program or script.`;
  }
  if (kind === 'path' && choice !== 'allow') {
    const verb = isChangesOnly(subject) ? 'change' : 'open';
    return `A program that Claude starts can still ${verb} ${isFolder(name) ? 'these files' : 'it'}.`;
  }
  if (kind === 'skill' && choice !== 'allow') {
    const typed = choice === 'ask' ? 'If you type the skill yourself, you only get a warning. ' : '';
    return `${typed}The rule is for this name. Some skills can also be started by a second name.`;
  }
  if (kind !== 'tool') return undefined;
  if (splitTool(name)) return 'A rule for one tool counts more than the rule for its service.';
  if (fileTools.has(name) && choice !== 'block') {
    return 'When your rule for a folder is stricter, that rule counts.';
  }
  return undefined;
}
