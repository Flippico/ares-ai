import { FlpSegmented } from '@flippico/design-system/segmented';
import { useRef, useState } from 'react';

import type { App, SkillMode as Mode, Skills } from '../api';
import { askNote, skillNote } from '../apps';

const TITLE = 'When a skill is new or has changed';

const modes: { label: string; value: Mode }[] = [
  { label: 'Warn me', value: 'warn' },
  { label: 'Block', value: 'block' },
];

const help: Record<Mode, string> = {
  warn: 'The tool asks you first. If you start the skill yourself, you get a warning. A skill with a critical finding is blocked until you approve it.',
  block:
    'The skill is blocked until you approve it. Skills that can’t be checked are blocked too, except the ones that are built into an AI tool.',
};

interface Props {
  skills: Skills;
  apps?: App[];
  onMode: (mode: Mode) => Promise<boolean>;
}

export function SkillMode({ skills, apps, onMode }: Props) {
  const [pending, setPending] = useState<Mode>();
  const latest = useRef(0);
  const mode = pending ?? skills.mode;

  // An app that never says when a skill starts can't ask about it either.
  const checked = apps?.filter(({ can }) => can.checkSkills !== 'no');
  const limits = [mode === 'warn' && askNote(checked, 'the skill'), skillNote(apps)];
  const limit = limits.filter(Boolean).join(' ');

  const change = async (next: Mode) => {
    const current = ++latest.current;
    setPending(next);
    await onMode(next);
    if (current === latest.current) setPending(undefined);
  };

  return (
    <section className="detail-section">
      <h3>{TITLE}</h3>
      <FlpSegmented
        label={TITLE}
        items={modes}
        value={mode}
        onFlpChange={(event) => void change(event.detail.value as Mode)}
      />
      <p className="muted">
        {help[mode]}
        {skills.quiet && ' Until you open Skills or change this, only critical findings count.'}
      </p>
      {limit && <p className="muted small">{limit}</p>}
    </section>
  );
}
