import { FlpAlert } from '@flippico/design-system/alert';
import type { ReactNode } from 'react';

import { Icon } from './Icon';

interface Props {
  title: string;
  text?: string;
  isOff?: boolean;
  // Nothing is wrong, and the user doesn't have to do anything.
  isInfo?: boolean;
  // A button.
  children?: ReactNode;
}

export function Notice({ title, text, isOff = false, isInfo = false, children }: Props) {
  return (
    <FlpAlert open live="polite" size="s" variant={isInfo ? 'neutral' : 'warning'} heading={title} className="notice">
      <Icon slot="icon" name={isInfo ? 'info' : isOff ? 'off' : 'warning'} />
      {text && <p className="muted small">{text}</p>}
      {children && <div className="notice-action">{children}</div>}
    </FlpAlert>
  );
}
