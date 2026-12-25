import { FlpButton } from '@flippico/design-system/button';
import { FlpInput } from '@flippico/design-system/input';
import { FlpSegmented } from '@flippico/design-system/segmented';
import { useEffect, useRef, useState } from 'react';

import { choiceText } from '../advice';
import type { Choice, Target } from '../api';
import { choices } from './ChoiceControl';

export type AddedKind = 'command' | 'path' | 'skill';

const fields: Record<AddedKind, { title: string; label: string; help: string }> = {
  command: { title: 'Add a command', label: 'Command', help: 'For example curl or git push.' },
  path: {
    title: 'Add a folder',
    label: 'Folder or file',
    help: 'For example ~/.ssh or ~/Documents/taxes.pdf.',
  },
  skill: { title: 'Add a skill', label: 'Skill name', help: 'For example deploy.' },
};

interface Props {
  kind: AddedKind;
  // Resolves to the error, or to '' when the choice is saved.
  onAdd: (target: Target, choice: Choice) => Promise<string>;
  onAdded: (target: Target) => void;
}

export function AddChoice({ kind, onAdd, onAdded }: Props) {
  const { title, label, help } = fields[kind];
  const [name, setName] = useState('');
  const [choice, setChoice] = useState<Choice>('ask');
  const [error, setError] = useState('');
  const input = useRef<HTMLElementTagNameMap['flp-input']>(null);
  const saving = useRef(false);

  useEffect(() => {
    void input.current?.updateComplete.then(() => input.current?.focus());
  }, []);

  const add = async () => {
    const target = { kind, name: name.trim() };
    if (!target.name || saving.current) return;
    saving.current = true;
    const problem = await onAdd(target, choice);
    saving.current = false;
    setError(problem);
    if (problem) input.current?.focus();
    else onAdded(target);
  };

  return (
    <form
      aria-labelledby="add-title"
      onSubmit={(event) => {
        event.preventDefault();
        void add();
      }}
    >
      <h2 className="detail-title" id="add-title" data-heading="item" tabIndex={-1}>
        {title}
      </h2>
      <div className="add-form">
        <FlpInput
          ref={input}
          label={label}
          helpText={error || help}
          invalid={error !== ''}
          spellCheck="false"
          autoCapitalize="none"
          autoCorrect="off"
          value={name}
          onInput={(event) => {
            setName(event.currentTarget.value);
            setError('');
          }}
        />
        <FlpSegmented
          label="Choice"
          items={choices}
          value={choice}
          onFlpChange={(event) => setChoice(event.detail.value as Choice)}
        />
        <p className="muted">{choiceText({ kind, name }, choice)}</p>
        <div>
          <FlpButton type="submit" variant="primary" disabled={!name.trim()}>
            Add
          </FlpButton>
        </div>
        <span className="sr-only" role="status">
          {error}
        </span>
      </div>
    </form>
  );
}
