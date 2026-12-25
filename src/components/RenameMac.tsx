import { FlpButton } from '@flippico/design-system/button';
import { FlpInput } from '@flippico/design-system/input';
import { FlpModal } from '@flippico/design-system/modal';
import { useRef, useState } from 'react';

import type { Ares } from '../useAres';

function Dialog({ ares, name, onClosed }: { ares: Ares; name: string; onClosed: () => void }) {
  const [open, setOpen] = useState(true);
  const [value, setValue] = useState(name);
  const [error, setError] = useState('');
  const save = async () => {
    const problem = await ares.account.rename(value.trim());
    if (problem) setError(problem);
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
          data-autofocus=""
          label="Name"
          helpText={error || 'You see this name in the list of your Macs.'}
          invalid={error !== ''}
          autoCorrect="off"
          maxlength={80}
          value={value}
          onInput={(event) => {
            setValue(event.currentTarget.value);
            setError('');
          }}
        />
        <span className="sr-only" role="status">
          {error}
        </span>
        <FlpButton slot="footer" onClick={() => setOpen(false)}>
          Cancel
        </FlpButton>
        <FlpButton slot="footer" type="submit" variant="primary" disabled={!value.trim()}>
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
