import { useId } from 'react';

import { Switch } from './Switch';

interface Props {
  title: string;
  help: string;
  checked: boolean;
  // Shown as off. The user's choice is kept.
  isLeftOut?: boolean;
  onChange: (on: boolean) => Promise<boolean>;
}

export function SettingRow({ title, help, checked, isLeftOut = false, onChange }: Props) {
  const id = useId();
  return (
    <div className="setting-row">
      <div className="grow">
        <strong>{title}</strong>
        <p className="muted" id={id}>
          {help}
        </p>
      </div>
      <Switch label={title} describedBy={id} checked={checked && !isLeftOut} disabled={isLeftOut} onChange={onChange} />
    </div>
  );
}
