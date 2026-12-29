import type { Abilities, AppId } from './api';
import { onlyWarns } from './stage';

interface AbilityText {
  id: keyof Abilities;
  title: string;
  no: (name: string, isScanned: boolean) => string;
  // What to know where it works.
  yes?: Partial<Record<AppId, string>>;
  // What is missing where it works only partly.
  partly?: Partial<Record<AppId, string>>;
}

const all: AbilityText[] = [
  {
    id: 'checkPrompts',
    title: 'Checks your prompts',
    no: (name) => `Ares AI can’t check what you write in ${name}.`,
    partly: {
      opencode: onlyWarns
        ? 'Warnings show only in Ares AI.'
        : 'A blocked prompt is replaced with a note. Warnings show only in Ares AI.',
      copilot: onlyWarns
        ? 'Warnings show only in Ares AI.'
        : 'A stopped prompt reaches Copilot only as a note. The chat still shows your own text. Warnings show only in Ares AI.',
    },
  },
  {
    id: 'followRules',
    title: 'Follows your rules',
    no: (name) => `Your rules don’t count in ${name}.`,
    partly: {
      codex: 'Folder rules don’t cover files that Codex reads through a command. Web searches aren’t checked.',
      copilot:
        'Copilot doesn’t say where the name of a connected service ends, so you can be asked again about one that you allowed.',
    },
  },
  {
    id: 'ask',
    title: 'Asks you first',
    no: (name) => `${name} can’t ask you first. Ares AI blocks the call instead.`,
    partly: { copilot: 'When Copilot works without you, as in autopilot, the call is blocked instead.' },
  },
  {
    id: 'hideOutput',
    title: onlyWarns
      ? 'Warns about sensitive data in files and command output'
      : 'Hides keys and passwords in files and command output',
    no: (name) => (onlyWarns ? `Ares AI can’t check what ${name} reads.` : `${name} can see the values.`),
    yes: onlyWarns ? { gemini: 'Not when a tool crashes.' } : undefined,
    partly: {
      codex: `Not in web search results, and not while a command is still running.${
        onlyWarns ? ' Of failed calls, only commands are checked.' : ''
      }`,
      kimi: onlyWarns
        ? 'Only in the first 2,000 characters. What comes after that isn’t checked.'
        : 'Only in the first 2,000 characters. Kimi Code can see values after that.',
      opencode: 'Not in the output of background commands.',
      copilot: 'Only in text, and not when a call runs out of time.',
    },
  },
  {
    id: 'hideFailedOutput',
    title: onlyWarns
      ? 'Warns about sensitive data when a command fails'
      : 'Hides keys and passwords when a command fails',
    no: (name) => `${name} can see the values in the output of failed commands.`,
    partly: {
      codex: 'Only for commands. Other failed tools aren’t checked.',
      gemini: 'Not when a tool crashes.',
    },
  },
  {
    id: 'subagents',
    title: 'Checks helper agents too',
    no: () => 'What helper agents do is not checked.',
  },
  {
    id: 'checkMessages',
    title: 'Checks messages between agents',
    no: (name) => `${name} encrypts these messages with most models, so Ares AI can’t read them.`,
    yes: { gemini: 'Ares AI looks at every message, but can miss an order in normal words.' },
    partly: {
      claude: 'Messages that an agent sends, and answers of helpers. Not every message that arrives by itself.',
      kimi: 'Messages that an agent sends, and the first 2,000 characters of an answer. Not reports from the background.',
      opencode: 'Messages that an agent sends, and answers. Not reports from the background.',
      copilot: 'Messages that an agent sends, and answers. Not reports from the background.',
    },
  },
  {
    id: 'checkSkills',
    title: 'Stops skills you haven’t approved',
    no: (name, isScanned) =>
      `${name} doesn’t tell Ares AI when a skill starts.${isScanned ? ' Ares AI scans the skills, but can’t stop one.' : ''}`,
    partly: {
      kimi: 'Only when Kimi Code starts the skill, not when you type its name.',
      gemini: 'Only when Gemini CLI starts the skill.',
      opencode: 'Only when opencode starts the skill, or when you attach it to a prompt.',
      copilot: 'Only when Copilot starts the skill, not when you type its name.',
    },
  },
];

// A warning about a failed command works like any other, so it has no line of its own.
export const abilities = all.filter(({ id }) => !(onlyWarns && id === 'hideFailedOutput'));

// Where an app isn't covered at all, by the codes in its limits.
export const uncovered: Record<string, string> = {
  'not-in-cloud-agent': 'The Copilot agent on GitHub’s servers. It doesn’t use the settings on your Mac.',
  'not-in-local-harness': 'Copilot in VS Code with the older choice “Local”.',
  'not-in-sandbox': 'Sessions in Copilot’s own sandbox. Ares AI may not work there.',
};
