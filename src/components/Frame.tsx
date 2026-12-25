import { useEffect } from 'react';
import type { ReactNode } from 'react';

import { focusHeading } from '../nav';
import { Mark } from './Icon';

// A screen of its own, without the rest of the app.
export function Frame({ title, text, children }: { title: string; text?: ReactNode; children: ReactNode }) {
  useEffect(focusHeading, [title]);
  return (
    <main className="first-start">
      <div className="first-drag" data-tauri-drag-region />
      <div className="first-content">
        <div className="first-mark" aria-hidden="true">
          <Mark size={56} />
        </div>
        <h1 data-heading="page" tabIndex={-1}>
          {title}
        </h1>
        {text}
        {children}
      </div>
    </main>
  );
}
