import { FlpIconButton } from '@flippico/design-system/icon-button';
import type { ComponentProps } from 'react';

import { Icon } from './Icon';

interface Props extends Omit<ComponentProps<typeof FlpIconButton>, 'name' | 'size' | 'children' | 'title'> {
  label: string;
  icon: ComponentProps<typeof Icon>['name'];
  'data-key'?: string;
}

export function IconButton({ label, icon, ...rest }: Props) {
  return (
    <FlpIconButton {...rest} size="icon-xs" label={label} title={label}>
      <Icon name={icon} />
    </FlpIconButton>
  );
}
