import { FlpBadge } from '@flippico/design-system/badge';
import type { ComponentProps, ReactNode } from 'react';

import { Icon } from './Icon';

interface Props {
  icon: ComponentProps<typeof Icon>['name'];
  variant: ComponentProps<typeof FlpBadge>['variant'];
  // Above the title of a page, or beside other text.
  isAlone?: boolean;
  children: ReactNode;
}

// The icon says the same as the colour.
export function Badge({ icon, variant, isAlone = false, children }: Props) {
  return (
    <FlpBadge className={isAlone ? 'badge needs-badge' : 'badge'} variant={variant}>
      <span className="badge-content">
        <Icon name={icon} size={12} />
        {children}
      </span>
    </FlpBadge>
  );
}
