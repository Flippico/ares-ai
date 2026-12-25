import { FlpSegmented } from '@flippico/design-system/segmented';
import { useRef, useState } from 'react';

import { ai } from '../ai';
import type { SkillMode as Mode, Skills } from '../api';

const TITLE = 'When a skill is new or has changed';

const modes: { label: string; value: Mode }[] = [
  { label: 'Warn me', value: 'warn' },
  { label: 'Block', value: 'block' },
];

const help: Record<Mode, string> = {
  warn: `${ai.app} asks you first. If you start the skill yourself, you get a warning. A skill with a critical finding is blocked until you approve it.`,
  block: `The skill is blocked until you approve it. Skills that can’t be checked are blocked too, except the ones that are built into ${ai.app}.`,
};

interface Props {
  skills: Skills;
  onMode: (mode: Mode) => Promise<boolean>;
}

export function SkillMode({ skills, onMode }: Props) {
  const [pending, setPending] = useState<Mode>();
  const latest = useRef(0);
  const mode = pending ?? skills.mode;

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
    </section>
  );
}
