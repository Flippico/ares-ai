import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { useRef } from 'react';

import { describeProtection } from '../protection';
import type { Ares } from '../useAres';
import { useLeaving } from '../useLeaving';
import { DamageDetails } from './DamageDetails';
import { Setting } from './Setting';
import { StatusGlyph } from './StatusGlyph';

// In the wide window the beam runs over the card in the sidebar.
export function Protection({ ares, hasBeam }: { ares: Ares; hasBeam: boolean }) {
  const { status, protect, retryStatus, reset } = ares;
  const view = describeProtection(status);
  const { state, title, text, damage, action } = view;
  const { leaving, cover, beam } = useLeaving(view);
  const heading = useRef<HTMLHeadingElement>(null);

  // The same place then holds a button that turns protection on or off, so focus moves to the heading.
  const resetThenFocus = async () => {
    if (await reset()) heading.current?.focus();
  };

  return (
    <FlpCard className="scanned">
      {leaving?.beam && hasBeam && (
        <span className="beam" ref={beam} aria-hidden="true">
          <span />
        </span>
      )}
      <div className="hero">
        <div className="hero-status">
          <StatusGlyph state={state} />
          <div className="grow" role="status">
            <h2 className="title" ref={heading} tabIndex={-1}>
              {title}
            </h2>
            {text && <p className="muted">{text}</p>}
            {damage && <DamageDetails more={damage.more} file={damage.file} />}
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
            key={damage ? 'reset' : 'action'}
            variant={action.on || damage ? 'primary' : 'default'}
            onClick={() => {
              if (damage) void resetThenFocus();
              else void (action.on === undefined ? retryStatus() : protect(action.on));
            }}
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
            onChange={ares.setBlocking}
          />
          <Setting
            id="masking"
            label="Hide keys and passwords in files and command output"
            help="Claude sees a placeholder and not the value. Personal data and the output of failed commands are not hidden."
            checked={status.value.masking}
            onChange={ares.setMasking}
          />
        </>
      )}
    </FlpCard>
  );
}
