import type { ReactNode } from 'react';

import { Icon } from './Icon';

interface Props {
  title: string;
  text?: string;
  isOff?: boolean;
  // A button.
  children?: ReactNode;
}

export function Notice({ title, text, isOff = false, children }: Props) {
  return (
    <div className="notice-card">
      <Icon name={isOff ? 'off' : 'warning'} />
      <div className="grow">
        <strong>{title}</strong>
        {text && <p className="muted small">{text}</p>}
        {children && <div className="notice-action">{children}</div>}
      </div>
    </div>
  );
}
