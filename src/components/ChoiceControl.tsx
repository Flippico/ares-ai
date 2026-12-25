import { FlpSegmented } from '@flippico/design-system/segmented';
import { useRef, useState } from 'react';

import { choiceLimit, choiceText } from '../advice';
import type { Choice, Target } from '../api';

export const choices: { label: string; value: Choice }[] = [
  { label: 'Allowed', value: 'allow' },
  { label: 'Ask me', value: 'ask' },
  { label: 'Blocked', value: 'block' },
];

export const choiceLabel = (choice: Choice) =>
  choices.find(({ value }) => value === choice)?.label ?? '';

interface Props {
  title: string;
  target: Target;
  choice: Choice;
  // Where the choice comes from when the target has no rule of its own.
  follows?: string;
  onChoice: (target: Target, choice: Choice) => Promise<boolean>;
}

export function ChoiceControl({ title, target, choice, follows, onChoice }: Props) {
  const [pending, setPending] = useState<Choice>();
  const latest = useRef(0);
  const shown = pending ?? choice;
  const limit = choiceLimit(target, shown);

  const change = async (next: Choice) => {
    const current = ++latest.current;
    setPending(next);
    await onChoice(target, next);
    if (current === latest.current) setPending(undefined);
  };

  return (
    <section className="detail-section">
      <h3>{title}</h3>
      <p className="muted">{choiceText(target, shown)}</p>
      <FlpSegmented
        label={title}
        items={choices}
        value={shown}
        onFlpChange={(event) => void change(event.detail.value as Choice)}
      />
      {follows && pending === undefined && (
        <p className="muted small">Same as {follows}, until you choose here.</p>
      )}
      {limit && <p className="muted small">{limit}</p>}
    </section>
  );
}
