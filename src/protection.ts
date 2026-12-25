import type { Status } from './api';
import type { GlyphState } from './components/StatusGlyph';
import { describeDamage, isDamaged } from './damage';
import type { Damage } from './damage';
import type { Loaded } from './loaded';

export interface ProtectionView {
  state: GlyphState;
  // One or two words for the sidebar and the toolbar.
  label: string;
  title: string;
  text?: string;
  damage?: Damage;
  action?: { label: string; on?: boolean };
}

export function describeProtection({ value: status, error }: Loaded<Status>): ProtectionView {
  if (isDamaged(error)) {
    const damage = describeDamage(error, 'settings');
    return {
      state: 'attention',
      label: 'Settings damaged',
      title: damage.title,
      text: damage.text,
      damage,
      action: { label: 'Use safe settings' },
    };
  }
  if (error !== undefined) {
    return {
      state: 'attention',
      label: 'Unknown',
      title: 'Can’t tell if protection is on',
      text: error,
      action: { label: 'Try again' },
    };
  }
  if (!status) return { state: 'loading', label: 'Checking', title: 'Checking protection' };
  if (!status.claudeFound) {
    return {
      state: 'attention',
      label: 'Not working',
      title: 'Claude Code not found',
      text: 'Install Claude Code and run it once, then come back here.',
    };
  }
  if (status.protection === 'broken') {
    return {
      state: 'attention',
      label: 'Needs repair',
      title: 'Protection needs repair',
      text: 'Some or all checks aren’t running in Claude Code.',
      action: { label: 'Repair', on: true },
    };
  }
  if (status.protection === 'off') {
    return {
      state: 'off',
      label: 'Off',
      title: 'Protection is off',
      text: status.masking
        ? 'Turn it on to check your prompts, the files Claude Code reads and command output.'
        : 'Turn it on to check every Claude Code prompt on this Mac before it is sent.',
      action: { label: 'Turn on', on: true },
    };
  }
  if (status.hooksDisabled) {
    return {
      state: 'attention',
      label: 'Not working',
      title: 'Claude Code has hooks turned off',
      text: 'Remove disableAllHooks from the Claude Code settings so Ares AI can run its checks.',
      action: { label: 'Turn off', on: false },
    };
  }
  const on = { state: 'protected', label: 'On', action: { label: 'Turn off', on: false } } as const;
  if (status.masking) {
    return {
      ...on,
      title: 'Watching prompts, files and command output',
      text: 'Checks run on this Mac. Ares AI never saves or sends the text it checks. Images, files you attach with @ and instruction files such as CLAUDE.md are not checked.',
    };
  }
  return {
    ...on,
    title: 'Watching your Claude Code prompts',
    text: 'Checks run on this Mac. Ares AI never saves or sends your prompts.',
  };
}

export const isActive = (status?: Status) =>
  status !== undefined && status.protection === 'on' && !status.hooksDisabled && status.claudeFound;
