const PREFIX = 'damaged: ';

export const isDamaged = (error?: string): error is `damaged: ${string}` =>
  error?.startsWith(PREFIX) ?? false;

export interface Damage {
  title: string;
  text: string;
  more: string[];
  file: string;
}

// A reset leaves a file that is not damaged as it is, so each case promises different things.
export function describeDamage(error: string, what: 'settings' | 'choices' | 'approvals'): Damage {
  const [file = ''] = error.slice(PREFIX.length).split(' is damaged');
  if (what === 'approvals') {
    return {
      title: 'Your skill approvals are damaged',
      text: 'Ares AI can’t read which skills you approved.',
      more: [
        'Use safe settings to start again. Your approvals will be gone, so you have to approve your skills again. Ares AI keeps a copy of the damaged file.',
      ],
      file,
    };
  }
  if (what === 'choices') {
    return {
      title: 'Your choices are damaged',
      text: 'Ares AI can’t read your saved choices for skills and tools.',
      more: [
        'Until you reset them, only the starting rules can apply.',
        'Use safe settings to go back to the starting rules. Your own choices will be gone, and your other settings stay as they are. Ares AI keeps a copy of the damaged file.',
      ],
      file,
    };
  }
  return {
    title: 'Your settings are damaged',
    text: 'Ares AI can’t read its saved settings.',
    more: [
      'If protection is on, Ares AI still checks with its default settings. It warns about prompts with sensitive data, but doesn’t block them.',
      'Use safe settings to start again. Prompts with sensitive data will be blocked, keys and passwords will be hidden, and the rules for skills and tools will be on. The skill check will be on and set to “Warn me”. If your own choices for skills and tools are damaged too, they will be gone. Ares AI keeps a copy of each damaged file.',
    ],
    file,
  };
}
