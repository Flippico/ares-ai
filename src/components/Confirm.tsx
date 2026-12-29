import { FlpButton } from '@flippico/design-system/button';
import { FlpModal } from '@flippico/design-system/modal';
import { useRef, useState } from 'react';

import type { FoundRow } from '../skills';
import { SeverityBadge } from './SeverityBadge';

interface DialogProps {
  title: string;
  lines: string[];
  rows?: FoundRow[];
  notes?: string[];
  confirm: string;
  disabled?: boolean;
  onConfirm: () => void;
  // The dialog is gone and has given focus back to what had it before.
  onClosed: () => void;
}

// The dialog's buttons stay visible however long the text is.
export function ConfirmDialog(props: DialogProps) {
  const { title, lines, rows = [], notes = [], confirm, disabled = false, onConfirm, onClosed } = props;
  const [open, setOpen] = useState(true);
  const confirmed = useRef<() => void>(undefined);
  const read = rows.map(({ severity = '', text, amount = '' }) => `${severity} ${text} ${amount}.`.trim());

  return (
    <FlpModal
      alert
      open={open}
      label={title}
      description={[...lines, ...read, ...notes].join(' ')}
      onFlpRequestClose={() => setOpen(false)}
      onFlpAfterHide={() => {
        onClosed();
        // After the dialog has given focus back, because the action may move it on.
        if (confirmed.current) setTimeout(confirmed.current);
      }}
    >
      <div className="confirm">
        {lines.map((line) => (
          <p key={line}>{line}</p>
        ))}
        {rows.length > 0 && (
          <ul className="found-rows" role="list">
            {rows.map(({ severity, text, amount }) => (
              <li key={`${severity} ${text}`}>
                {severity && <SeverityBadge severity={severity} />}
                <span className="grow">{text}</span>
                {amount && <span className="muted small">{amount}</span>}
              </li>
            ))}
          </ul>
        )}
        {notes.map((note) => (
          <p className="muted" key={note}>
            {note}
          </p>
        ))}
      </div>
      <FlpButton slot="footer" data-autofocus="" onClick={() => setOpen(false)}>
        Cancel
      </FlpButton>
      <FlpButton
        slot="footer"
        variant="primary"
        disabled={disabled}
        onClick={() => {
          confirmed.current = onConfirm;
          setOpen(false);
        }}
      >
        {confirm}
      </FlpButton>
    </FlpModal>
  );
}

interface Props extends Omit<DialogProps, 'onClosed'> {
  label: string;
  size?: 's' | 'm' | 'l';
  variant?: 'default' | 'primary';
}

// A button that asks in a dialog first.
export function Confirm({ label, size = 'm', variant = 'default', ...dialog }: Props) {
  // What the dialog asks about, as it was when it opened. What is approved is what was shown, also
  // when the page changes below the dialog.
  const [asked, setAsked] = useState<typeof dialog>();
  const trigger = useRef<HTMLElementTagNameMap['flp-button']>(null);

  return (
    <>
      <FlpButton
        ref={trigger}
        size={size}
        variant={variant}
        disabled={dialog.disabled ?? false}
        aria-haspopup="dialog"
        onClick={() => {
          // The dialog gives focus back to what had it when it opened.
          trigger.current?.focus();
          setAsked(dialog);
        }}
      >
        {label}
      </FlpButton>
      {asked && (
        <ConfirmDialog
          {...asked}
          disabled={dialog.disabled ?? false}
          onClosed={() => setAsked(undefined)}
        />
      )}
    </>
  );
}
