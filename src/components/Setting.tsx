import { FlpSwitch } from '@flippico/design-system/switch';
import { useState } from 'react';

interface Props {
  id: string;
  label: string;
  help: string;
  checked: boolean;
  onChange: (on: boolean) => Promise<boolean>;
}

export function Setting({ id, label, help, checked, onChange }: Props) {
  const [pending, setPending] = useState<boolean>();

  const change = async (control: { checked: boolean }, next: boolean) => {
    setPending(next);
    const saved = await onChange(next);
    setPending(undefined);
    if (!saved) control.checked = !next;
  };

  return (
    <div className="setting">
      <FlpSwitch
        checked={pending ?? checked}
        aria-describedby={`${id}-help`}
        onFlpChange={(event) => {
          const control = event.target as HTMLElement & { checked: boolean };
          void change(control, control.checked);
        }}
      >
        {label}
      </FlpSwitch>
      <p className="muted" id={`${id}-help`}>
        {help}
      </p>
    </div>
  );
}
