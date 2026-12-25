import { isCredential, nounOf, sourceName, whatWasFound } from './alertText';
import type { Alert, Choice, Finding, Target } from './api';
import { isUnchecked, readable, splitTool } from './describe';
import { skillReasonText } from './rules';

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

const usesOf = ({ kind, name }: Target) => {
  const object = sourceName({ kind: kind === 'tool' ? 'tool' : 'command', name });
  switch (kind) {
    case 'command':
      return `runs ${object}`;
    case 'path':
      return `opens ${object}`;
    case 'skill':
      return `starts ${object}`;
    case 'new-server':
      return 'uses a new service';
    case 'server':
      return `uses ${readable(name)}`;
    case 'tool':
      return `uses ${object}`;
  }
};
export const whenClaude = (target: Target) => `When Claude ${usesOf(target)}`;
export const nextTimeClaude = (target: Target) => `Next time Claude ${usesOf(target)}`;

export function choiceText({ kind }: Target, choice: Choice) {
  const before =
    kind === 'command'
      ? 'the command runs'
      : kind === 'path'
        ? 'Claude opens or changes it'
        : kind === 'skill'
          ? 'the skill starts'
          : 'Claude uses it';
  if (choice === 'allow') return `With Ask me, Claude Code asks you before ${before}.`;
  if (choice === 'ask') return `Claude Code asks you before ${before}.`;
  if (kind === 'command') {
    return 'The command does not run, and Claude is told that you don’t allow it.';
  }
  return kind === 'skill'
    ? 'The skill does not start, and Claude is told that you don’t allow it.'
    : 'Claude can’t use it, and is told that you don’t allow it.';
}

// A limit of the choice that would otherwise surprise.
export function choiceLimit({ kind, name }: Target, choice: Choice) {
  if (kind === 'command' && choice === 'block') {
    return 'A blocked command can still be started by another program or script.';
  }
  if (kind === 'skill' && choice === 'ask') {
    return 'If you type a skill yourself, Ask me only shows a warning.';
  }
  if (kind === 'server' || (kind === 'tool' && splitTool(name))) {
    return 'A choice for one tool counts more than the choice for its service.';
  }
  return undefined;
}
