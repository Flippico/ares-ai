import { FlpSwitch } from '@flippico/design-system/switch';
import { useState } from 'react';
import type { ReactNode } from 'react';

interface Props {
  checked: boolean;
  onChange: (on: boolean) => Promise<boolean>;
  // Either the text beside the switch, or its name for screen readers.
  children?: ReactNode;
  label?: string;
  describedBy?: string;
}

// Shows the new value while it is being saved, and goes back when that fails.
export function Switch({ checked, onChange, children, label, describedBy }: Props) {
  const [pending, setPending] = useState<boolean>();

  const change = async (control: { checked: boolean }, next: boolean) => {
    setPending(next);
    const saved = await onChange(next);
    setPending(undefined);
    if (!saved) control.checked = !next;
  };

  return (
    <FlpSwitch
      checked={pending ?? checked}
      aria-label={label}
      aria-describedby={describedBy}
      onFlpChange={(event) => {
        const control = event.target as HTMLElement & { checked: boolean };
        void change(control, control.checked);
      }}
    >
      {children}
    </FlpSwitch>
  );
}
