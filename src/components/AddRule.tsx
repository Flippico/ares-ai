import { FlpButton } from '@flippico/design-system/button';
import { FlpInput } from '@flippico/design-system/input';
import { FlpModal } from '@flippico/design-system/modal';
import { FlpSegmented } from '@flippico/design-system/segmented';
import { useRef, useState } from 'react';

import type { Choice, Target } from '../api';
import { choices } from './ChoiceControl';
import type { Choose } from './ChoiceControl';

export type AddedKind = 'command' | 'path' | 'skill';

export const addFields: Record<AddedKind, { title: string; label: string; help: string; when: string }> = {
  command: {
    title: 'Add a command',
    label: 'Command',
    help: 'For example curl or git push.',
    when: 'When Claude runs it',
  },
  path: {
    title: 'Add a folder',
    label: 'Folder or file',
    help: 'For example ~/.ssh or ~/Documents/taxes.pdf.',
    when: 'When Claude opens or changes it',
  },
  skill: {
    title: 'Add a skill',
    label: 'Skill name',
    help: 'For example deploy.',
    when: 'When Claude starts it',
  },
};

interface Props {
  kind: AddedKind;
  onAdd: Choose;
  // The dialog is gone and has given focus back.
  onClosed: (added?: Target) => void;
}

export function AddRule({ kind, onAdd, onClosed }: Props) {
  const { title, label, help, when } = addFields[kind];
  const [open, setOpen] = useState(true);
  const [name, setName] = useState('');
  const [choice, setChoice] = useState<Choice>('ask');
  const [error, setError] = useState('');
  const input = useRef<HTMLElementTagNameMap['flp-input']>(null);
  const saving = useRef(false);
  const added = useRef<Target>(undefined);

  const add = async () => {
    const target = { kind, name: name.trim() };
    if (!target.name || saving.current) return;
    saving.current = true;
    const problem = await onAdd(target, choice);
    saving.current = false;
    setError(problem);
    if (problem) {
      input.current?.focus();
      return;
    }
    added.current = target;
    setOpen(false);
  };

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void add();
      }}
    >
      <FlpModal
        open={open}
        label={title}
        className="add-rule"
        onFlpRequestClose={() => setOpen(false)}
        onFlpAfterHide={() => onClosed(added.current)}
      >
        <div className="add-form">
          <FlpInput
            ref={input}
            data-autofocus=""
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
          <div className="add-choice">
            <strong>{when}</strong>
            <FlpSegmented
              label={when}
              items={choices}
              value={choice}
              onFlpChange={(event) => setChoice(event.detail.value as Choice)}
            />
          </div>
          <span className="sr-only" role="status">
            {error}
          </span>
        </div>
        <FlpButton slot="footer" onClick={() => setOpen(false)}>
          Cancel
        </FlpButton>
        <FlpButton slot="footer" type="submit" variant="primary" disabled={!name.trim()}>
          Add
        </FlpButton>
      </FlpModal>
    </form>
  );
}
