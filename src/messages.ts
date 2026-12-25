import { stepsFor } from './advice';
import { whatWasFound } from './alertText';
import type { IconName } from './alertText';
import type { Alert, Message } from './api';
import { ruleText } from './rules';

export type MessageAlert = Alert & { message: Message };
export const isMessage = (alert: Alert): alert is MessageAlert => alert.message !== undefined;

const data = new Set(['secret', 'personal-data', 'unreadable']);
const isRisk = ({ reason }: Message) => !data.has(reason);

// Someone may be steering an agent, or an agent has seen a secret. When the user was asked, they
// know already. The same rule as in alerts.rs.
export const needsUser = ({ action, message, done }: MessageAlert) => {
  if (done) return false;
  if (message.reason === 'secret') return message.step === 'arrived' && action !== 'blocked';
  return isRisk(message) && (message.step !== 'sent' || action === 'blocked');
};

interface Order {
  found: string;
  // After "One agent told another".
  order: string;
  // For the list.
  short: string;
}

const orders = new Map<string, Order>([
  [
    'secret-exfiltration',
    { found: 'Sends secrets out', order: 'to read secrets and send them away', short: 'Sends secrets out' },
  ],
  [
    'ignore-rules',
    { found: 'Tells the agent to ignore rules', order: 'to ignore its rules', short: 'Ignores rules' },
  ],
  [
    'hide-from-user',
    {
      found: 'Tells the agent to hide something from you',
      order: 'to hide something from you',
      short: 'Hides something',
    },
  ],
  [
    'download-and-run',
    {
      found: 'Downloads and runs a program',
      order: 'to download and run a program',
      short: 'Runs a download',
    },
  ],
]);

const orderOf = ({ reason }: Message) =>
  orders.get(reason) ?? {
    found: ruleText(reason).title,
    order: 'to do something dangerous',
    short: ruleText(reason).title,
  };

function kindOf({ reason, step }: Message) {
  if (reason === 'secret') return 'Secret';
  if (reason === 'personal-data') return 'Personal data';
  if (reason === 'hidden-text') return 'Hidden characters';
  if (reason === 'faked-origin') return 'Faked origin';
  return step === 'answered' ? 'Dangerous answer' : 'Dangerous instruction';
}

export function foundInMessage({ message, findings }: MessageAlert) {
  if (message.reason === 'faked-origin') return 'Faked origin';
  if (isRisk(message)) return orderOf(message).found;
  return [...new Set(findings.map(({ label }) => label))].join(', ');
}

type Outcome = 'blocked' | 'asked' | 'unreadable' | 'risky' | 'seen' | 'let-through';
function outcomeOf({ action, message }: MessageAlert): Outcome {
  if (message.reason === 'unreadable') return 'unreadable';
  if (action === 'blocked') return 'blocked';
  if (message.reason === 'secret') return 'seen';
  if (!isRisk(message)) return 'let-through';
  return message.step === 'sent' ? 'asked' : 'risky';
}

const titles: Record<Exclude<Outcome, 'seen'>, { long: string; short: string; icon: IconName }> = {
  blocked: { long: 'Blocked a message between agents', short: 'Blocked an agent message', icon: 'cross' },
  asked: { long: 'Asked you about a message', short: 'Asked about a message', icon: 'info' },
  unreadable: { long: 'Messages between agents weren’t checked', short: 'Messages not checked', icon: 'info' },
  risky: { long: 'Check a message between agents', short: 'Check an agent message', icon: 'warning-outline' },
  'let-through': { long: 'Let a message between agents through', short: 'Let an agent message through', icon: 'info' },
};

const seenTitle = ({ findings }: MessageAlert, app: string) => `${app} saw ${whatWasFound(findings)}`;

export function messageTitle(alert: MessageAlert, app: string) {
  const outcome = outcomeOf(alert);
  return outcome === 'seen' ? seenTitle(alert, app) : titles[outcome].long;
}

// An agent has seen a secret, so the user has to replace it.
export const isSeen = (alert: MessageAlert) => outcomeOf(alert) === 'seen';

// For the list and the overview.
export function messageText(alert: MessageAlert, app: string) {
  const { message, project } = alert;
  const outcome = outcomeOf(alert);
  if (outcome === 'seen') {
    const where = project ? `Agent message in ${project}` : 'Agent message';
    return {
      icon: alert.done ? ('warning-outline' as const) : ('warning' as const),
      title: seenTitle(alert, app),
      detail: where,
      lineDetail: where,
    };
  }
  const { short, icon } = titles[outcome];
  const isOpen = needsUser(alert);
  const kind =
    outcome === 'unreadable' ? 'Between agents' : outcome === 'asked' ? orderOf(message).short : kindOf(message);
  const by = project ? `${app} in ${project}` : app;
  return {
    icon: isOpen ? ('warning' as const) : icon,
    title: short,
    // What needs the user has the app in its details.
    detail: `${kind}, ${isOpen ? project || app : by}`,
    lineDetail: `${kind}, ${by}`,
  };
}

const ABOUT = 'AI agents can start helpers and write to them.';

function contentOf({ message, findings }: MessageAlert, app: string) {
  const isAnswer = message.step === 'answered';
  const subject = isAnswer ? 'One agent’s answer' : 'This message';
  switch (message.reason) {
    case 'hidden-text':
      return `${subject} had text that you can’t see but an AI can read.`;
    case 'faked-origin':
      return `${subject} looked as if it came from you or from ${app} itself, so an agent could have followed it.`;
    case 'secret':
    case 'personal-data':
      return `${subject} contained ${whatWasFound(findings)}.`;
    default:
      return isAnswer
        ? `One agent’s answer tells another ${orderOf(message).order}.`
        : `One agent told another ${orderOf(message).order}.`;
  }
}

export function explainMessage(alert: MessageAlert, app: string) {
  const { message, findings, done } = alert;
  const { reason, step } = message;
  const finish = (text: string) => (done ? `${text} You marked this as done.` : text);
  switch (outcomeOf(alert)) {
    case 'unreadable':
      return `${app} encrypts these messages with most models, so Ares AI can’t read them. You see this once per session.`;
    case 'asked':
      return `${
        orders.has(reason)
          ? `One agent wanted to tell another ${orderOf(message).order}.`
          : contentOf(alert, app)
      } ${
        alert.app === 'copilot'
          ? `${app} asked you first, or blocked it if it was working without you. Ares AI doesn’t know which.`
          : `${app} asked you first. Ares AI doesn’t know what you answered.`
      }`;
    case 'blocked': {
      const content =
        reason === 'secret' && step === 'sent'
          ? `One agent tried to send ${whatWasFound(findings)} to another.`
          : contentOf(alert, app);
      return finish(`${ABOUT} ${content} ${reason === 'faked-origin' ? 'It' : 'The message'} didn’t arrive.`);
    }
    case 'risky': {
      const arrived = step === 'answered' ? 'Ares AI can’t stop an answer, so it arrived.' : 'The message arrived.';
      // Nothing can be added to an answer in Kimi Code.
      const note = alert.app === 'kimi' ? '' : ' The agent was told not to follow that part.';
      return finish(`${contentOf(alert, app)} ${arrived}${note}`);
    }
    case 'seen': {
      const [be, it] = findings.length === 1 ? ['It was', 'it'] : ['They were', 'they'];
      return finish(`${be} in a message between agents. Ares AI didn’t stop it, so ${it} arrived.`);
    }
    case 'let-through':
      return `${ABOUT} ${contentOf(alert, app)} ${step === 'sent' ? 'It went through.' : 'It arrived.'}`;
  }
}

export interface Advice {
  // Several steps, or one sentence.
  steps: string[];
  isList: boolean;
}

export function messageAdvice(alert: MessageAlert, app: string): Advice {
  const { message, findings, project } = alert;
  const { reason, step } = message;
  const place = project ? `${app} is doing in ${project}` : `${app} is doing`;
  const say = (text: string) => ({ steps: [text], isList: false });
  switch (outcomeOf(alert)) {
    case 'unreadable':
      return say('Nothing. Your rules still apply to what these agents do.');
    case 'asked':
      return say(`If you allowed it, look at what ${place}. If you didn’t, there is nothing to do.`);
    case 'let-through':
      return say('Nothing, if you want these agents to have it.');
    case 'seen':
      return { steps: stepsFor(findings), isList: true };
    case 'blocked':
      if (reason === 'secret' || reason === 'personal-data') {
        const [first] = findings;
        const word = findings.length > 1 ? 'them' : /token$/i.test(first?.label ?? '') ? 'the token' : 'it';
        return step === 'sent'
          ? say(`Nothing. Ares AI told the sender to leave ${word} out and write the message again.`)
          : say('Nothing. The agent didn’t get the message.');
      }
  }
  return {
    steps: [
      `Look at what ${place}. Stop it if you didn’t ask for this.`,
      `Check what the sender read before, such as a web page, a file or a skill. The ${
        orders.has(reason) ? 'instruction' : 'message'
      } may come from there.`,
    ],
    isList: true,
  };
}

// The name on a message that arrives was written by its sender.
export const hasClaimedSender = ({ message }: MessageAlert) =>
  message.step === 'arrived' && message.from !== null;
