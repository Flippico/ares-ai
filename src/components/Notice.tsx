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
    <div className="notice-card">
      <Icon name={isInfo ? 'info' : isOff ? 'off' : 'warning'} />
      <div className="grow">
        <strong>{title}</strong>
        {text && <p className="muted small">{text}</p>}
        {children && <div className="notice-action">{children}</div>}
      </div>
    </div>
  );
}
