import { FlpButton } from '@flippico/design-system/button';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { useEffect, useRef, useState } from 'react';

import type { Item } from '../activity';
import { fade, ms, wait } from '../motion';
import type { Nav } from '../nav';
import { count } from '../skills';
import type { Ares } from '../useAres';
import { ConfirmDialog } from './Confirm';
import { Icon } from './Icon';
import { ItemDetail } from './ItemDetail';
import { Menu } from './Menu';
import { Notices } from './Notices';
import { DetailPane, ListPane, NoMatches } from './Pane';
import { Items } from './Rows';

interface Props {
  ares: Ares;
  nav: Nav;
  isNarrow: boolean;
  backLabel?: string;
  needs: Item[];
  history: Item[];
  isLoading: boolean;
}

export function ActivityPage({ ares, nav, isNarrow, backLabel, needs, history, isLoading }: Props) {
  const { place, search, select, open, home } = nav;
  const [asking, setAsking] = useState(false);
  const past = useRef<HTMLDivElement>(null);
  const query = search?.trim().toLowerCase() ?? '';
  const matching = (items: Item[]) =>
    query ? items.filter(({ title, detail }) => `${title} ${detail}`.toLowerCase().includes(query)) : items;
  const shownNeeds = matching(needs);
  const shownHistory = matching(history);

  const all = [...needs, ...history];
  const chosen = all.find(({ id }) => id === place.item);
  const first = shownNeeds[0] ?? shownHistory[0];
  const toPick = !isNarrow && !isLoading && !chosen ? first?.id : undefined;
  // Keeps the item in view, also when newer ones arrive.
  useEffect(() => {
    if (toPick !== undefined) select(toPick, true);
  }, [toPick, select]);
  const hasNoMatches = query !== '' && ares.alerts.value !== undefined && !first;
  const item = hasNoMatches ? undefined : (chosen ?? (isNarrow ? undefined : first));
  const showsItem = item && !(isNarrow && place.isPicked);

  const detail = item && (
    <DetailPane key={item.id} label={item.title}>
      <ItemDetail
        item={item}
        needsUser={needs.includes(item)}
        ares={ares}
        nav={nav}
        onDone={home}
      />
    </DetailPane>
  );
  if (isNarrow && showsItem) return detail;

  const clear = async () => {
    const leaving = { current: undefined as Animation | undefined };
    await ares.clearHistory(async () => {
      if (!past.current) return;
      leaving.current = fade(past.current, 1, 0, '--exit');
      await wait(ms('--exit'));
    });
    leaving.current?.cancel();
  };
  const openItem = (id: string) =>
    isNarrow ? open({ ...place, item: id, isPicked: false }) : select(id);
  const list = (label: string, items: Item[], shown: Item[]) => (
    <Items all={items} shown={shown} label={label} selected={isNarrow ? undefined : item?.id} onOpen={openItem} />
  );

  return (
    <>
      <ListPane
        nav={nav}
        title="Activity"
        isNarrow={isNarrow}
        backLabel={backLabel}
        searchLabel="Search activity"
        action={
          <Menu
            label="More"
            className="icon-button"
            placement="bottom-end"
            items={[{ value: 'clear', label: 'Clear history', disabled: history.length === 0 }]}
            onSelect={() => setAsking(true)}
          >
            <Icon name="more" />
          </Menu>
        }
      >
        <Notices ares={ares} nav={nav} />
        {query && (
          <p className="sr-only" role="status">
            {count(shownNeeds.length + shownHistory.length, 'match', 'matches')}
          </p>
        )}
        {isLoading && <FlpSkeleton size="s" lines={5} className="list-note" />}
        {shownNeeds.length > 0 && (
          <h2 className="list-label">
            Needs you <span className="list-count">{shownNeeds.length}</span>
          </h2>
        )}
        {needs.length > 0 && list('Needs you', needs, shownNeeds)}
        {ares.alerts.value && (
          <div ref={past}>
            {(shownHistory.length > 0 || !query) && (
              <h2 className="list-label">
                <span className="grow">History</span>
                {isNarrow && history.length > 0 && (
                  <FlpButton size="s" variant="text" onClick={() => setAsking(true)}>
                    Clear
                  </FlpButton>
                )}
              </h2>
            )}
            {list('History', history, shownHistory)}
            {history.length === 0 && !query && <p className="muted list-note">Nothing here yet.</p>}
          </div>
        )}
        {hasNoMatches && <NoMatches />}
        {asking && (
          <ConfirmDialog
            title="Clear history?"
            lines={[
              `This removes ${count(history.length, 'entry', 'entries')}. What needs you stays, and so do your rules and approvals.`,
            ]}
            confirm="Clear history"
            onConfirm={() => void clear()}
            onClosed={() => setAsking(false)}
          />
        )}
      </ListPane>
      {!isNarrow &&
        (detail ?? (
          <DetailPane label="Details">
            {!isLoading && !hasNoMatches && ares.alerts.value && <p className="muted">Nothing has happened yet.</p>}
          </DetailPane>
        ))}
    </>
  );
}
