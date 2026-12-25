import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpSwitch } from '@flippico/design-system/switch';
import { useState } from 'react';

import type { Status } from '../api';
import type { Loaded } from '../loaded';
import { StatusGlyph } from './StatusGlyph';
import type { GlyphState } from './StatusGlyph';

interface View {
  state: GlyphState;
  title: string;
  text?: string;
  action?: { label: string; on?: boolean };
}

function describe({ value: status, error }: Loaded<Status>): View {
  if (error !== undefined) {
    return {
      state: 'attention',
      title: 'Can’t tell if protection is on',
      text: error,
      action: { label: 'Try again' },
    };
  }
  if (!status) return { state: 'loading', title: 'Checking protection' };
  if (!status.claudeFound) {
    return {
      state: 'attention',
      title: 'Claude Code not found',
      text: 'Install Claude Code and run it once, then come back here.',
    };
  }
  if (status.protection === 'broken') {
    return {
      state: 'attention',
      title: 'Protection needs repair',
      text: 'Claude Code can’t reach Ares AI, so prompts aren’t being checked.',
      action: { label: 'Repair', on: true },
    };
  }
  if (status.protection === 'off') {
    return {
      state: 'off',
      title: 'Protection is off',
      text: 'Turn it on to check every Claude Code prompt on this Mac before it is sent.',
      action: { label: 'Turn on', on: true },
    };
  }
  if (status.hooksDisabled) {
    return {
      state: 'attention',
      title: 'Claude Code has hooks turned off',
      text: 'Remove disableAllHooks from the Claude Code settings so Ares AI can check prompts.',
      action: { label: 'Turn off', on: false },
    };
  }
  return {
    state: 'protected',
    title: 'Watching your Claude Code prompts',
    text: 'Checks run on this Mac. Ares AI never saves or sends your prompts.',
    action: { label: 'Turn off', on: false },
  };
}

interface Props {
  status: Loaded<Status>;
  onRetry: () => Promise<boolean>;
  onProtection: (on: boolean) => Promise<boolean>;
  onBlocking: (on: boolean) => Promise<boolean>;
}

export function Protection({ status, onRetry, onProtection, onBlocking }: Props) {
  const [pending, setPending] = useState<boolean>();
  const { state, title, text, action } = describe(status);

  const changeBlocking = async (control: { checked: boolean }, next: boolean) => {
    setPending(next);
    const saved = await onBlocking(next);
    setPending(undefined);
    if (!saved) control.checked = !next;
  };

  return (
    <FlpCard>
      <div className="hero">
        <StatusGlyph state={state} />
        <div className="grow" role="status">
          <h1>{title}</h1>
          {text && <p className="muted">{text}</p>}
        </div>
        {action && (
          <FlpButton
            variant={action.on ? 'primary' : 'default'}
            onClick={() => void (action.on === undefined ? onRetry() : onProtection(action.on))}
          >
            {action.label}
          </FlpButton>
        )}
      </div>
      {status.value && (
        <div className="setting">
          <FlpSwitch
            checked={pending ?? status.value.blocking}
            aria-describedby="blocking-help"
            onFlpChange={(event) => {
              const control = event.target as HTMLElement & { checked: boolean };
              void changeBlocking(control, control.checked);
            }}
          >
            Block prompts with sensitive data
          </FlpSwitch>
          <p className="muted" id="blocking-help">
            When this is off, Ares AI warns you but the prompt is still sent to Claude.
          </p>
        </div>
      )}
    </FlpCard>
  );
}
