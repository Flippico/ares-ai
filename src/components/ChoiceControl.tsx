import { FlpSegmented } from '@flippico/design-system/segmented';
import { useRef, useState } from 'react';

import { choiceLimit, choiceText } from '../advice';
import type { App, Choice, Target } from '../api';
import type { Entry } from '../targets';
import { Icon } from './Icon';

export const choices: { label: string; value: Choice }[] = [
  { label: 'Allowed', value: 'allow' },
  { label: 'Ask me', value: 'ask' },
  { label: 'Blocked', value: 'block' },
];

export const choiceLabel = (choice: Choice) =>
  choices.find(({ value }) => value === choice)?.label ?? '';

// Resolves to the error, or to '' when the choice is saved.
export type Choose = (target: Target, choice: Choice) => Promise<string>;

// Shows the new choice while it is being saved, and goes back when that fails.
export function useChoice({ target, choice }: Entry, onChoice: Choose) {
  const [pending, setPending] = useState<Choice>();
  const [error, setError] = useState('');
  const latest = useRef(0);

  const change = async (next: Choice) => {
    const current = ++latest.current;
    setPending(next);
    setError('');
    const problem = await onChoice(target, next);
    if (current !== latest.current) return;
    setPending(undefined);
    setError(problem);
  };
  return { shown: pending ?? choice, isSaving: pending !== undefined, error, change };
}

interface ChoicesProps {
  label: string;
  state: ReturnType<typeof useChoice>;
}

export function Choices({ label, state }: ChoicesProps) {
  return (
    <FlpSegmented
      label={label}
      items={choices}
      value={state.shown}
      onFlpChange={(event) => void state.change(event.detail.value as Choice)}
    />
  );
}

export function SaveError({ entry, error }: { entry: Entry; error: string }) {
  return (
    <div role="status">
      {error && (
        <p className="save-error">
          <Icon name="stop" />
          <span>
            Couldn’t save. {entry.hasRule ? 'The rule' : 'It'} is still {choiceLabel(entry.choice)}.
            <span className="muted small">{error}</span>
          </span>
        </p>
      )}
    </div>
  );
}

interface Props {
  title: string;
  entry: Entry;
  note?: string;
  // Some of them can't do what the choice says.
  apps?: App[];
  onChoice: Choose;
}

export function ChoiceControl({ title, entry, note, apps, onChoice }: Props) {
  const state = useChoice(entry, onChoice);
  const limit = choiceLimit(entry, state.shown, apps);

  return (
    <section className="detail-section">
      <h3>{title}</h3>
      <p className="muted">{choiceText(entry, state.shown, apps)}</p>
      <div>
        <Choices label={title} state={state} />
        <SaveError entry={entry} error={state.error} />
      </div>
      {entry.follows && !state.isSaving && (
        <p className="muted small">Same as {entry.follows}, until you choose here.</p>
      )}
      {limit && <p className="muted small">{limit}</p>}
      {note && <p className="muted small">{note}</p>}
    </section>
  );
}
