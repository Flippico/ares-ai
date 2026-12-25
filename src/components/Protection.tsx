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
      text: 'Some or all checks aren’t running in Claude Code.',
      action: { label: 'Repair', on: true },
    };
  }
  if (status.protection === 'off') {
    return {
      state: 'off',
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
      title: 'Claude Code has hooks turned off',
      text: 'Remove disableAllHooks from the Claude Code settings so Ares AI can run its checks.',
      action: { label: 'Turn off', on: false },
    };
  }
  if (status.masking) {
    return {
      state: 'protected',
      title: 'Watching prompts, files and command output',
      text: 'Checks run on this Mac. Ares AI never saves or sends the text it checks. Images, files you attach with @ and instruction files such as CLAUDE.md are not checked.',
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

interface SettingProps {
  id: string;
  label: string;
  help: string;
  checked: boolean;
  onChange: (on: boolean) => Promise<boolean>;
}

function Setting({ id, label, help, checked, onChange }: SettingProps) {
  const [pending, setPending] = useState<boolean>();

  const change = async (control: { checked: boolean }, next: boolean) => {
    setPending(next);
    const saved = await onChange(next);
    setPending(undefined);
    if (!saved) control.checked = !next;
  };

  return (
    <div className="setting">
      <FlpSwitch
        checked={pending ?? checked}
        aria-describedby={`${id}-help`}
        onFlpChange={(event) => {
          const control = event.target as HTMLElement & { checked: boolean };
          void change(control, control.checked);
        }}
      >
        {label}
      </FlpSwitch>
      <p className="muted" id={`${id}-help`}>
        {help}
      </p>
    </div>
  );
}

interface Props {
  status: Loaded<Status>;
  onRetry: () => Promise<boolean>;
  onProtection: (on: boolean) => Promise<boolean>;
  onBlocking: (on: boolean) => Promise<boolean>;
  onMasking: (on: boolean) => Promise<boolean>;
}

export function Protection({ status, onRetry, onProtection, onBlocking, onMasking }: Props) {
  const { state, title, text, action } = describe(status);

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
        <>
          <Setting
            id="blocking"
            label="Block prompts with sensitive data"
            help="When this is off, Ares AI warns you but the prompt is still sent to Claude."
            checked={status.value.blocking}
            onChange={onBlocking}
          />
          <Setting
            id="masking"
            label="Hide keys and passwords in files and command output"
            help="Claude sees a placeholder and not the value. Personal data and the output of failed commands are not hidden."
            checked={status.value.masking}
            onChange={onMasking}
          />
        </>
      )}
    </FlpCard>
  );
}
