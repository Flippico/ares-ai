import { FlpButton } from '@flippico/design-system/button';
import { FlpModal } from '@flippico/design-system/modal';
import { useRef, useState } from 'react';

interface Props {
  label: string;
  title: string;
  lines: string[];
  confirm: string;
  size?: 's' | 'm';
  disabled?: boolean;
  onConfirm: () => void;
}

// A button that asks in a dialog first. The dialog's buttons stay visible however long the text is.
export function Confirm({ label, title, lines, confirm, size, disabled, onConfirm }: Props) {
  const [open, setOpen] = useState(false);
  const [mounted, setMounted] = useState(false);
  const trigger = useRef<HTMLElementTagNameMap['flp-button']>(null);
  const confirmed = useRef<() => void>(undefined);

  return (
    <>
      <FlpButton
        ref={trigger}
        size={size ?? 'm'}
        disabled={disabled ?? false}
        aria-haspopup="dialog"
        onClick={() => {
          // The dialog gives focus back to what had it when it opened.
          trigger.current?.focus();
          setMounted(true);
          setOpen(true);
        }}
      >
        {label}
      </FlpButton>
      {mounted && (
        <FlpModal
          alert
          open={open}
          size="s"
          label={title}
          description={lines.join(' ')}
          onFlpRequestClose={() => setOpen(false)}
          onFlpAfterHide={() => {
            setMounted(false);
            const action = confirmed.current;
            confirmed.current = undefined;
            // After the dialog has given focus back, because the action may move it on.
            if (action) setTimeout(action);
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
            disabled={disabled ?? false}
            onClick={() => {
              confirmed.current = onConfirm;
              setOpen(false);
            }}
          >
            {confirm}
          </FlpButton>
        </FlpModal>
      )}
    </>
  );
}
