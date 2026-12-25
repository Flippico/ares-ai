import { Switch } from './Switch';

interface Props {
  id: string;
  label: string;
  help: string;
  checked: boolean;
  onChange: (on: boolean) => Promise<boolean>;
}

export function Setting({ id, label, help, checked, onChange }: Props) {
  return (
    <div className="setting" data-section={id} tabIndex={-1}>
      <Switch checked={checked} onChange={onChange} describedBy={`${id}-help`}>
        {label}
      </Switch>
      <p className="muted" id={`${id}-help`}>
        {help}
      </p>
    </div>
  );
}
