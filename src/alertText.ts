import type { Alert, Finding } from './api';
import { isUnchecked, readable, splitPath, splitTool } from './describe';
import { shortTime } from './when';

export type IconName =
  | 'warning'
  | 'warning-outline'
  | 'stop'
  | 'stop-outline'
  | 'lock'
  | 'cross'
  | 'info'
  | 'check'
  | 'dot';

const nouns = new Map([
  ['private-key', 'a private key'],
  ['aws-access-key', 'an AWS access key'],
  ['aws-secret-key', 'an AWS secret key'],
  ['github-token', 'a GitHub token'],
  ['gitlab-token', 'a GitLab token'],
  ['slack-token', 'a Slack token'],
  ['slack-webhook', 'a Slack webhook'],
  ['openai-key', 'an OpenAI API key'],
  ['anthropic-key', 'an Anthropic API key'],
  ['google-api-key', 'a Google API key'],
  ['stripe-key', 'a Stripe secret key'],
  ['npm-token', 'an npm token'],
  ['onepassword-token', 'a 1Password token'],
  ['jwt', 'a JSON web token'],
  ['connection-string', 'a connection string with a password'],
  ['url-credentials', 'an address with a password'],
  ['generic-secret', 'a password or secret'],
  ['payment-card', 'a card number'],
  ['iban', 'a bank account number'],
  ['pesel', 'a PESEL number'],
  ['nip', 'a NIP number'],
]);

const personal = new Set(['payment-card', 'iban', 'pesel', 'nip']);
export const isCredential = ({ kind }: Finding) => !personal.has(kind);

export const nounOf = ({ kind, label }: Finding) => nouns.get(kind) ?? label;

export function whatWasFound(findings: Finding[]) {
  const [first] = findings;
  if (!first) return 'sensitive data';
  if (findings.length === 1) return nounOf(first);
  return `${findings.length} ${findings.every(isCredential) ? 'secrets' : 'sensitive values'}`;
}

// The tool or program an alert is about, as it is called in a sentence.
export function sourceName({ kind, name }: Alert['source']) {
  if (kind === 'file') return splitPath(name).file;
  const connected = kind === 'tool' ? splitTool(name) : undefined;
  return connected ? readable(connected.tool) : name;
}

function originOf(source: Alert['source']) {
  const name = sourceName(source);
  if (source.kind === 'command') return name ? `Output of ${name}` : 'Output of a command';
  if (source.kind === 'tool') return name ? `Result of ${name}` : 'Result of a tool';
  if (source.kind === 'prompt') return 'Your prompt';
  return name || 'A file';
}

const UNREADABLE = 'Too large or unreadable';

interface Text {
  icon: IconName;
  title: string;
  detail: string;
  // The parts that differ on the overview, where the row itself already names the source.
  lineTitle: string;
  lineDetail: string;
}

export function alertText(alert: Alert): Text {
  const { action, source, findings, project, at } = alert;
  const inside = (text: string) => (project ? `${text} in ${project}` : text);
  const comma = (text: string) => (project ? `${text}, in ${project}` : text);
  const place = [project, shortTime(at)].filter(Boolean).join(', ');
  const name = sourceName(source);
  const origin = originOf(source);
  const what = whatWasFound(findings);
  const text = (icon: IconName, title: string, detail: string, line = title, lineDetail = place) => ({
    icon,
    title,
    detail,
    lineTitle: line,
    lineDetail,
  });

  if (isUnchecked(alert)) {
    const title = `${origin} was not checked`;
    return text('info', title, comma(UNREADABLE), title, `${comma(UNREADABLE)}, ${shortTime(at)}`);
  }
  switch (action) {
    case 'exposed':
      return text(alert.done ? 'warning-outline' : 'warning', `Claude saw ${what}`, inside(origin));
    case 'masked': {
      if (findings.length === 1) {
        const where = source.kind === 'file' ? `in ${name}` : `from ${name}`;
        return text('lock', `Hid ${what}`, inside(origin), name ? `Hid ${what} ${where}` : undefined);
      }
      const kind = source.kind === 'file' ? 'File' : source.kind === 'command' ? 'Command' : 'Tool';
      const where = source.kind === 'file' ? name : origin.replace(/^\w/, (first) => `the ${first.toLowerCase()}`);
      return text('lock', `Hid ${what} in ${where}`, inside(kind));
    }
    case 'blocked': {
      const labels = [...new Set(findings.map(({ label }) => label))].join(', ');
      return text('cross', 'Stopped a prompt', comma(labels), `Stopped a prompt with ${what}`);
    }
    case 'warned':
      return text(
        'warning-outline',
        'Sent a prompt with a warning',
        inside('Your prompt'),
        `Sent a prompt with ${what}`,
      );
    case 'denied': {
      const connected = source.kind === 'tool' ? splitTool(source.name) : undefined;
      if (connected) {
        const service = readable(connected.service);
        return text(
          'cross',
          `Blocked ${name}`,
          comma(`Your rule for ${service}`),
          `Blocked ${name} from ${service}`,
        );
      }
      const object =
        source.kind === 'file' ? `access to ${name}` : source.kind === 'skill' ? `the skill ${name}` : name;
      return text('cross', `Blocked ${object || 'a tool'}`, comma('Your rule'));
    }
    case 'skill-blocked':
      return text('cross', `Blocked the skill ${name}`, inside('Skill check'));
    case 'skill-warned':
      return text('warning-outline', `Warned about the skill ${name}`, inside('Skill check'));
  }
}
