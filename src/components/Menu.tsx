import { FlpDropdown } from '@flippico/design-system/dropdown';
import { FlpMenu } from '@flippico/design-system/menu';
import { FlpMenuItem } from '@flippico/design-system/menu-item';
import { FlpMenuLabel } from '@flippico/design-system/menu-label';
import { Fragment } from 'react';
import type { ReactNode } from 'react';

interface MenuEntry {
  value: string;
  label: string;
  detail?: string;
  // Set on every item of a menu that shows which one is chosen.
  isCurrent?: boolean;
  disabled?: boolean;
  // The title of the group that starts with this item.
  group?: string;
}

interface Props {
  // Read out for a trigger that shows only an icon.
  label?: string;
  className: string;
  children: ReactNode;
  items: MenuEntry[];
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
        {items.map(({ value, label: text, detail, isCurrent, disabled, group }) => (
          <Fragment key={value}>
            {group && <FlpMenuLabel>{group}</FlpMenuLabel>}
            <FlpMenuItem
              value={value}
              disabled={disabled ?? false}
              type={isCurrent === undefined ? 'normal' : 'radio'}
              checked={isCurrent ?? false}
            >
              {text}
              {detail && (
                <span slot="suffix" className="muted small">
                  {detail}
                </span>
              )}
            </FlpMenuItem>
          </Fragment>
        ))}
      </FlpMenu>
    </FlpDropdown>
  );
}
