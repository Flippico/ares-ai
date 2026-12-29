import { Icon } from './Icon';

// The help under a text field, or what is wrong with its value.
export function FieldNote({ error, help }: { error: string; help: string }) {
  return (
    <span slot="help-text" className="field-note">
      {error && <Icon name="cross" size={12} />}
      {error || help}
    </span>
  );
}
