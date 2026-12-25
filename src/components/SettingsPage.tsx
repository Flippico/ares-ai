import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { useLayoutEffect } from 'react';

import type { Nav } from '../nav';
import type { Ares } from '../useAres';
import { Protection } from './Protection';
import { Setting } from './Setting';

export function SettingsPage({ ares, nav, isNarrow }: { ares: Ares; nav: Nav; isNarrow: boolean }) {
  const { section } = nav.place;
  const policy = ares.policy.value;
  const isLoaded = ares.status.value !== undefined;

  useLayoutEffect(() => {
    if (!section || !isLoaded) return;
    const target = document.querySelector<HTMLElement>(`[data-section="${section}"]`);
    target?.scrollIntoView({ block: 'center' });
    target?.focus({ preventScroll: true });
  }, [section, isLoaded]);

  return (
    <>
      <Protection ares={ares} hasBeam={isNarrow} />
      <FlpCard>
        <h2>What Claude may use</h2>
        <p className="muted">
          Ares AI only makes things stricter. Allowed still follows Claude Code’s own permissions.
        </p>
        {policy && (
          <Setting
            id="rules"
            label="Use my rules"
            help="When this is off, your rules for skills, commands, folders, services and tools ask about nothing and block nothing."
            checked={policy.enabled}
            onChange={ares.setRules}
          />
        )}
        <div className="setting">
          <p>How skills are checked is set on the Skills page.</p>
          <FlpButton data-key="to-skills" onClick={() => nav.open({ page: 'skills' })}>
            Open Skills
          </FlpButton>
        </div>
      </FlpCard>
      {ares.status.value?.licenseChecked === false && (
        <p className="muted">This is a development build. It runs without a license check.</p>
      )}
    </>
  );
}
