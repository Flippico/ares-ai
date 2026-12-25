import { FlpButton } from '@flippico/design-system/button';
import { useState } from 'react';
import type { ReactNode } from 'react';

import { formatNumber } from '../skills';

const SHOWN = 20;

interface Props<T> {
  items: T[];
  className?: string;
  label: string;
  children: (item: T, index: number) => ReactNode;
}

// A list that shows its first rows, and the rest on request.
export function ShowMore<T>({ items, className, label, children }: Props<T>) {
  const [expanded, setExpanded] = useState(false);
  return (
    <>
      <ul className={className} role="list" aria-label={label}>
        {items.slice(0, expanded ? undefined : SHOWN).map(children)}
      </ul>
      {items.length > SHOWN && (
        <div className="more">
          <FlpButton size="s" aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
            {expanded ? `Show the first ${SHOWN}` : `Show all ${formatNumber(items.length)}`}
          </FlpButton>
        </div>
      )}
    </>
  );
}
