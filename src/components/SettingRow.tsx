import { useId } from 'react';

import { Switch } from './Switch';

interface Props {
  title: string;
  help: string;
  checked: boolean;
  onChange: (on: boolean) => Promise<boolean>;
}

export function SettingRow({ title, help, checked, onChange }: Props) {
  const id = useId();
  return (
    <div className="setting-row">
      <div className="grow">
        <strong>{title}</strong>
        <p className="muted" id={id}>
          {help}
        </p>
      </div>
      <Switch label={title} describedBy={id} checked={checked} onChange={onChange} />
    </div>
  );
}
