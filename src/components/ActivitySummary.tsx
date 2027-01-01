import type { CSSProperties } from 'react';

import type { Item } from '../activity';
import type { Nav } from '../nav';
import { count, formatNumber } from '../skills';
import type { Ares } from '../useAres';
import { Icon } from './Icon';
import { ReplacedValues } from './ReplacedValues';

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
  ares: Ares;
  nav: Nav;
  current?: Kind;
  selected?: string;
  onPick: (kind?: Kind) => void;
}

// How much there is of each kind, with a dot for each item. A tile shows only its kind in the list.
export function ActivitySummary({ groups, needs, isLoading, ares, nav, current, selected, onPick }: Props) {
  const { replaced } = ares;
  const title = isLoading
    ? 'Looking at what happened'
    : needs === 0
      ? 'Nothing needs you'
      : count(needs, 'thing needs you', 'things need you');
  return (
    <section className="summary" aria-label="Summary">
      <div className="live-head">
        <p className="summary-title grow" data-tauri-drag-region>
          {title}
        </p>
        {replaced !== undefined && replaced.total > 0 && (
          <div className="replaced-count">
            <Icon name="lock" size={14} />
            <ReplacedValues ares={ares} nav={nav} id="activity" />
            <span className="muted">{formatNumber(replaced.day)} in the last 24 hours</span>
          </div>
        )}
      </div>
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
