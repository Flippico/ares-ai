import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { useLayoutEffect, useRef, useState } from 'react';

import type { Status } from '../api';
import type { Loaded } from '../loaded';
import { cancelAll, fade, reducedMotion, sweep, wipe } from '../motion';
import { Setting } from './Setting';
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

// The view that is going away. It lies on top of the new one until its animation ends.
interface Leaving {
  view: View;
  beam: boolean;
}

function leave(from: View, to: View, running?: Leaving): Leaving | undefined {
  if (from.state === 'off' && to.state === 'protected') return { view: from, beam: true };
  if (from.title === to.title || (from.state === 'protected' && to.state === 'protected')) {
    return running;
  }
  // The first load has nothing to fade, and a change during another one shows the new state at once.
  if (from.state === 'loading' || running) return undefined;
  return { view: from, beam: false };
}

interface Props {
  status: Loaded<Status>;
  onRetry: () => Promise<boolean>;
  onProtection: (on: boolean) => Promise<boolean>;
  onBlocking: (on: boolean) => Promise<boolean>;
  onMasking: (on: boolean) => Promise<boolean>;
}

export function Protection({ status, onRetry, onProtection, onBlocking, onMasking }: Props) {
  const view = describe(status);
  const { state, title, text, action } = view;
  const [shown, setShown] = useState(view);
  const [leaving, setLeaving] = useState<Leaving>();
  const cover = useRef<HTMLDivElement>(null);
  const beam = useRef<HTMLSpanElement>(null);

  if (title !== shown.title || text !== shown.text) {
    setShown(view);
    const next = leave(shown, view, leaving);
    if (next !== leaving) setLeaving(next);
  }

  useLayoutEffect(() => {
    if (!leaving || !cover.current) return;
    const animations =
      beam.current && !reducedMotion()
        ? [wipe(cover.current, beam.current, '--scan'), ...sweep(beam.current, '--scan')]
        : [fade(cover.current, 1, 0, '--crossfade')];
    let current = true;
    void Promise.all(animations.map((each) => each.finished)).then(
      () => {
        if (current) setLeaving(undefined);
      },
      () => {},
    );
    return () => {
      current = false;
      cancelAll(animations);
    };
  }, [leaving]);

  return (
    <FlpCard className="scanned">
      {leaving?.beam && <span className="beam" ref={beam} aria-hidden="true" />}
      <div className="hero">
        <div className="hero-status">
          <StatusGlyph state={state} />
          <div className="grow" role="status">
            <h1>{title}</h1>
            {text && <p className="muted">{text}</p>}
          </div>
          {leaving && (
            <div className="leaving" ref={cover} aria-hidden="true">
              <StatusGlyph state={leaving.view.state} />
              <div className="grow">
                <p className="title">{leaving.view.title}</p>
                {leaving.view.text && <p className="muted">{leaving.view.text}</p>}
              </div>
            </div>
          )}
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
