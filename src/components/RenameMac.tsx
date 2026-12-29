import { FlpButton } from '@flippico/design-system/button';
import { FlpInput } from '@flippico/design-system/input';
import { FlpModal } from '@flippico/design-system/modal';
import { useRef, useState } from 'react';

import type { Ares } from '../useAres';
import { FieldNote } from './FieldNote';

const MAX_LENGTH = 80;

function problemOf(name: string) {
  if (!name) return 'Enter a name.';
  if (/[<>]/.test(name)) return 'The name can’t contain < or >.';
  return Array.from(name).length > MAX_LENGTH ? `Use ${MAX_LENGTH} characters or fewer.` : '';
}

function Dialog({ ares, name, onClosed }: { ares: Ares; name: string; onClosed: () => void }) {
  const [open, setOpen] = useState(true);
  const [value, setValue] = useState(name);
  const [error, setError] = useState('');
  const input = useRef<HTMLElementTagNameMap['flp-input']>(null);
  const save = async () => {
    const name = value.trim();
    const problem = problemOf(name) || (await ares.account.rename(name));
    setError(problem);
    if (problem) input.current?.focus();
    else setOpen(false);
  };
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <FlpModal
        open={open}
        label="Name this Mac"
        onFlpRequestClose={() => setOpen(false)}
        onFlpAfterHide={onClosed}
      >
        <FlpInput
          ref={input}
          data-autofocus=""
          label="Name"
          invalid={error !== ''}
          autoCorrect="off"
          value={value}
          onInput={(event) => {
            setValue(event.currentTarget.value);
            setError('');
          }}
        >
          <FieldNote error={error} help="You see this name in the list of your Macs." />
        </FlpInput>
        <span className="sr-only" role="status">
          {error}
        </span>
        <FlpButton slot="footer" onClick={() => setOpen(false)}>
          Cancel
        </FlpButton>
        <FlpButton slot="footer" type="submit" variant="primary">
          Save
        </FlpButton>
      </FlpModal>
    </form>
  );
}

export function RenameMac({ ares, name }: { ares: Ares; name: string }) {
  const [asking, setAsking] = useState(false);
  const trigger = useRef<HTMLElementTagNameMap['flp-button']>(null);
  return (
    <>
      <FlpButton
        ref={trigger}
        size="s"
        aria-label="Rename this Mac"
        aria-haspopup="dialog"
        onClick={() => {
          trigger.current?.focus();
          setAsking(true);
        }}
      >
        Rename
      </FlpButton>
      {asking && <Dialog ares={ares} name={name} onClosed={() => setAsking(false)} />}
    </>
  );
}
