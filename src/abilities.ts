import type { Abilities, AppId } from './api';

interface AbilityText {
  id: keyof Abilities;
  title: string;
  no: (name: string, isScanned: boolean) => string;
  // What to know where it works.
  yes?: Partial<Record<AppId, string>>;
  // What is missing where it works only partly.
  partly?: Partial<Record<AppId, string>>;
}

export const abilities: AbilityText[] = [
  {
    id: 'checkPrompts',
    title: 'Checks your prompts',
    no: (name) => `Ares AI can’t check what you write in ${name}.`,
    partly: { opencode: 'A blocked prompt is replaced with a note. Warnings show only in Ares AI.' },
  },
  {
    id: 'followRules',
    title: 'Follows your rules',
    no: (name) => `Your rules don’t count in ${name}.`,
    partly: {
      codex: 'Folder rules don’t cover files that Codex reads through a command. Web searches aren’t checked.',
    },
  },
  {
    id: 'ask',
    title: 'Asks you first',
    no: (name) => `${name} can’t ask you first. Ares AI blocks the call instead.`,
  },
  {
    id: 'hideOutput',
    title: 'Hides keys and passwords in files and command output',
    no: (name) => `${name} can see the values.`,
    partly: {
      codex: 'Not in web search results, and not while a command is still running.',
      kimi: 'Only in the first 2,000 characters. Kimi Code can see values after that.',
      opencode: 'Not in the output of background commands.',
    },
  },
  {
    id: 'hideFailedOutput',
    title: 'Hides them when a command fails',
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
    },
  },
];
