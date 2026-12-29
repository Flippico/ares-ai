import type { CSSProperties } from 'react';

import type { Item } from '../activity';
import { count } from '../skills';

export type Kind = 'tools' | 'seen' | 'skills' | 'history';

export const kindOf = ({ alert, skill }: Item): Exclude<Kind, 'history'> =>
  alert ? 'seen' : skill ? 'skills' : 'tools';

export const kindTitles: Record<Kind, string> = {
  tools: 'AI tools',
  seen: 'Seen by AI',
  skills: 'Skills to check',
  history: 'History',
};

const DOTS = 36;

interface Props {
  groups: { kind: Kind; items: Item[] }[];
  needs: number;
  isLoading: boolean;
  current?: Kind;
  selected?: string;
  onPick: (kind?: Kind) => void;
}

// How much there is of each kind, with a dot for each item. A tile shows only its kind in the list.
export function ActivitySummary({ groups, needs, isLoading, current, selected, onPick }: Props) {
  const title = isLoading
    ? 'Looking at what happened'
    : needs === 0
      ? 'Nothing needs you'
      : count(needs, 'thing needs you', 'things need you');
  return (
    <section className="summary" aria-label="Summary">
      <p className="summary-title" data-tauri-drag-region>
        {title}
      </p>
      <div className="summary-tiles">
        {groups.map(({ kind, items }) => (
          <button
            key={kind}
            type="button"
            className="summary-tile"
            data-kind={kind}
            data-key={`kind:${kind}`}
            aria-pressed={current === kind}
            onClick={() => onPick(current === kind ? undefined : kind)}
          >
            <span className="summary-count">{items.length}</span>
            <span className="summary-name">{kindTitles[kind]}</span>
            <span className="summary-dots" aria-hidden="true">
              {items.slice(0, DOTS).map(({ id }, index) => (
                <span key={id} data-selected={id === selected} style={{ '--index': index } as CSSProperties} />
              ))}
            </span>
          </button>
        ))}
      </div>
    </section>
  );
}
