import { FlpButton } from '@flippico/design-system/button';
import { FlpModal } from '@flippico/design-system/modal';
import { useRef, useState } from 'react';

interface DialogProps {
  title: string;
  lines: string[];
  confirm: string;
  disabled?: boolean;
  onConfirm: () => void;
  // The dialog is gone and has given focus back to what had it before.
  onClosed: () => void;
}

// The dialog's buttons stay visible however long the text is.
export function ConfirmDialog(props: DialogProps) {
  const { title, lines, confirm, disabled = false, onConfirm, onClosed } = props;
  const [open, setOpen] = useState(true);
  const confirmed = useRef<() => void>(undefined);

  return (
    <FlpModal
      alert
      open={open}
      size="s"
      label={title}
      description={lines.join(' ')}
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
  size?: 's' | 'm';
}

// A button that asks in a dialog first.
export function Confirm({ label, size = 'm', ...dialog }: Props) {
  const [asking, setAsking] = useState(false);
  const trigger = useRef<HTMLElementTagNameMap['flp-button']>(null);

  return (
    <>
      <FlpButton
        ref={trigger}
        size={size}
        disabled={dialog.disabled ?? false}
        aria-haspopup="dialog"
        onClick={() => {
          // The dialog gives focus back to what had it when it opened.
          trigger.current?.focus();
          setAsking(true);
        }}
      >
        {label}
      </FlpButton>
      {asking && <ConfirmDialog {...dialog} onClosed={() => setAsking(false)} />}
    </>
  );
}
