import { FlpButton } from '@flippico/design-system/button';
import { FlpDropdown } from '@flippico/design-system/dropdown';
import { FlpMenu } from '@flippico/design-system/menu';
import { FlpMenuItem } from '@flippico/design-system/menu-item';
import { FlpMenuLabel } from '@flippico/design-system/menu-label';
import { Fragment } from 'react';
import type { ComponentProps, ReactNode } from 'react';

import { Icon } from './Icon';
import { IconButton } from './IconButton';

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
  // Read out in place of the text, or the name of an icon.
  label?: string;
  // A trigger that shows only an icon.
  icon?: ComponentProps<typeof IconButton>['icon'];
  variant?: 'default' | 'ghost';
  className?: string;
  children?: ReactNode;
  items: MenuEntry[];
  placement?: 'bottom-start' | 'bottom-end';
  onSelect: (value: string) => void;
}

export function Menu({ label = '', icon, variant = 'default', className, children, items, placement = 'bottom-start', onSelect }: Props) {
  return (
    <FlpDropdown placement={placement} distance={4} className="menu">
      {icon ? (
        <IconButton slot="trigger" label={label} icon={icon} />
      ) : (
        <FlpButton slot="trigger" size="s" variant={variant} className={className} aria-label={label || undefined}>
          {children}
          <Icon slot="suffix" name="down" size={10} />
        </FlpButton>
      )}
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
