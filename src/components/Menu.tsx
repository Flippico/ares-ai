import { FlpDropdown } from '@flippico/design-system/dropdown';
import { FlpMenu } from '@flippico/design-system/menu';
import { FlpMenuItem } from '@flippico/design-system/menu-item';
import type { ReactNode } from 'react';

interface Props {
  // Read out for a trigger that shows only an icon.
  label?: string;
  className: string;
  children: ReactNode;
  items: { value: string; label: string; detail?: string; isCurrent?: boolean; disabled?: boolean }[];
  placement?: 'bottom-start' | 'bottom-end';
  onSelect: (value: string) => void;
}

export function Menu({ label, className, children, items, placement = 'bottom-start', onSelect }: Props) {
  return (
    <FlpDropdown placement={placement} distance={4} className="menu">
      <button slot="trigger" type="button" className={className} aria-label={label} title={label}>
        {children}
      </button>
      <FlpMenu onFlpSelect={(event) => onSelect(event.detail.item.value)}>
        {items.map(({ value, label: text, detail, isCurrent, disabled }) => (
          <FlpMenuItem
            key={value}
            value={value}
            disabled={disabled ?? false}
            aria-current={isCurrent ? 'page' : undefined}
          >
            {text}
            {detail && (
              <span slot="suffix" className="muted small">
                {detail}
              </span>
            )}
          </FlpMenuItem>
        ))}
      </FlpMenu>
    </FlpDropdown>
  );
}
