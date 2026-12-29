import { onlyWarns } from './stage';

const PREFIX = 'damaged: ';

export const isDamaged = (error?: string): error is `damaged: ${string}` =>
  error?.startsWith(PREFIX) ?? false;

export interface Damage {
  title: string;
  text: string;
  // What happens with safe settings.
  reset: string;
  file: string;
}

const COPY = 'Ares AI keeps a copy of';

// A reset leaves a file that is not damaged as it is, so each case promises different things.
const kinds = {
  settings: {
    title: 'Your settings are damaged',
    text: 'Ares AI can’t read its saved settings. If protection is on, it still checks with its default settings. It warns about prompts with sensitive data, but doesn’t block them.',
    reset: `${onlyWarns ? 'Ares AI warns you about sensitive data' : 'Prompts with sensitive data are blocked, keys and passwords are hidden'}, and rules and skill checks are on. If your own rules are damaged too, they will be gone. ${COPY} each damaged file.`,
  },
  choices: {
    title: 'Your rules are damaged',
    text: 'Ares AI can’t read your saved rules. Until you start again, only the rules set by Ares AI can apply.',
    reset: `The rules set by Ares AI come back. Your own rules will be gone, and your other settings stay as they are. ${COPY} the damaged file.`,
  },
  approvals: {
    title: 'Your skill approvals are damaged',
    text: 'Ares AI can’t read which skills you approved.',
    reset: `Your approvals will be gone, so you have to approve your skills again. ${COPY} the damaged file.`,
  },
};

export function describeDamage(error: string, what: keyof typeof kinds): Damage {
  const [file = ''] = error.slice(PREFIX.length).split(' is damaged');
  return { ...kinds[what], file };
}
