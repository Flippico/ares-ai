import { FlpButton } from '@flippico/design-system/button';
import { FlpInput } from '@flippico/design-system/input';
import { FlpSegmented } from '@flippico/design-system/segmented';
import { useRef, useState } from 'react';

import type { Choice, Target } from '../api';
import { choices } from './ChoiceList';

type Kind = 'command' | 'path' | 'skill';

const kinds: { label: string; value: Kind }[] = [
  { label: 'Command', value: 'command' },
  { label: 'Folder or file', value: 'path' },
  { label: 'Skill', value: 'skill' },
];

const fields: Record<Kind, { label: string; help: string }> = {
  command: { label: 'Command', help: 'For example curl or git push.' },
  path: { label: 'Folder or file', help: 'For example ~/.ssh or ~/Documents/taxes.pdf.' },
  skill: { label: 'Skill name', help: 'For example deploy.' },
};

interface Props {
  // Resolves to the error, or to '' when the choice is saved.
  onAdd: (target: Target, choice: Choice) => Promise<string>;
}

export function AddChoice({ onAdd }: Props) {
  const [kind, setKind] = useState<Kind>('command');
  const [name, setName] = useState('');
  const [choice, setChoice] = useState<Choice>('ask');
  const [error, setError] = useState('');
  const [added, setAdded] = useState('');
  const input = useRef<HTMLElementTagNameMap['flp-input']>(null);
  const saving = useRef(false);

  const add = async () => {
    const wanted = name.trim();
    if (!wanted || saving.current) return;
    saving.current = true;
    setAdded('');
    const problem = await onAdd({ kind, name: wanted }, choice);
    saving.current = false;
    setError(problem);
    if (!problem) {
      setName('');
      setAdded(`Added ${wanted}.`);
    }
    input.current?.focus();
  };

  return (
    <form
      className="check"
      aria-label="Add a choice"
      onSubmit={(event) => {
        event.preventDefault();
        void add();
      }}
    >
      <FlpSegmented
        size="s"
        label="What to add"
        items={kinds}
        value={kind}
        onFlpChange={(event) => {
          setKind(event.detail.value as Kind);
          setError('');
          setAdded('');
        }}
      />
      <FlpInput
        ref={input}
        label={fields[kind].label}
        helpText={error || fields[kind].help}
        invalid={error !== ''}
        spellCheck="false"
        autoCapitalize="none"
        autoCorrect="off"
        value={name}
        onInput={(event) => {
          setName(event.currentTarget.value);
          setError('');
          setAdded('');
        }}
      />
      <FlpSegmented
        className="choice"
        size="s"
        label="Choice"
        items={choices}
        value={choice}
        onFlpChange={(event) => setChoice(event.detail.value as Choice)}
      />
      <div className="check-actions">
        <FlpButton type="submit" variant="primary" disabled={!name.trim()}>
          Add
        </FlpButton>
        <span className="grow" role="status">
          {added}
          {error && <span className="sr-only">{error}</span>}
        </span>
      </div>
    </form>
  );
}
