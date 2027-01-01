import { FlpButton } from '@flippico/design-system/button';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { useEffect, useRef, useState } from 'react';

import type { Item } from '../activity';
import type { AppId } from '../api';
import { namesOf } from '../apps';
import { fade, ms, wait } from '../motion';
import type { Nav } from '../nav';
import { count } from '../skills';
import type { Ares } from '../useAres';
import { ActivitySummary, kindOf, kindTitles } from './ActivitySummary';
import type { Kind } from './ActivitySummary';
import { ConfirmDialog } from './Confirm';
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
  const [filter, setFilter] = useState<AppId>();
  const [picked, setPicked] = useState<Kind>();
  const past = useRef<HTMLDivElement>(null);
  const query = search?.trim().toLowerCase() ?? '';
  // Only worth a menu when the alerts come from more than one app.
  const seen = new Set(ares.alerts.value?.map(({ app }) => app));
  const apps = ares.apps.value?.map(({ id }) => id).filter((id) => seen.has(id)) ?? [];
  const only = apps.length > 1 && filter !== undefined && apps.includes(filter) ? filter : undefined;
  const nameOf = namesOf(ares.apps.value);
  const inFilter = (items: Item[]) => (only ? items.filter((item) => item.apps.includes(only)) : items);
  const matching = (items: Item[]) =>
    inFilter(items).filter(
      ({ title, detail }) => !query || `${title} ${detail}`.toLowerCase().includes(query),
    );
  const groups = [
    ...(['tools', 'seen', 'skills'] as const).map((each) => ({
      kind: each,
      items: inFilter(needs).filter((item) => kindOf(item) === each),
    })),
    { kind: 'history' as const, items: inFilter(history) },
  ].filter(({ kind, items }) => kind === 'history' || items.length > 0);
  // Once the last item of a kind is done, everything shows again.
  const kind = groups.some((group) => group.kind === picked) ? picked : undefined;
  const isShown = (each: Kind) => kind === undefined || kind === each;
  const needGroups = groups.filter((group) => group.kind !== 'history');
  const shownNeeds = needGroups.flatMap((group) => (isShown(group.kind) ? matching(group.items) : []));
  const shownHistory = isShown('history') ? matching(history) : [];
  const pick = (next?: Kind) => {
    setPicked(next);
    const items = groups.find((group) => group.kind === next)?.items;
    if (!isNarrow && items?.[0]) select(items[0].id, true);
  };

  const all = inFilter([...needs, ...history]);
  const chosen = all.find(({ id }) => id === place.item);
  const first = shownNeeds[0] ?? shownHistory[0];
  const toPick = !isNarrow && !isLoading && !chosen ? first?.id : undefined;
  // An item that was opened from elsewhere, such as the list of replaced values, must be in the list.
  useEffect(() => {
    if (!place.item || place.isPicked) return;
    if ([...shownNeeds, ...shownHistory].some(({ id }) => id === place.item)) return;
    setFilter(undefined);
    setPicked(undefined);
  }, [place.item, place.isPicked]);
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

  const summary = (
    <ActivitySummary
      groups={groups}
      needs={inFilter(needs).length}
      isLoading={isLoading}
      ares={ares}
      nav={nav}
      current={kind}
      selected={isNarrow ? undefined : item?.id}
      onPick={pick}
    />
  );

  return (
    <div className="activity">
      {!isNarrow && summary}
      <div className="activity-panes">
        <ListPane
          nav={nav}
          title="Activity"
          isNarrow={isNarrow}
          backLabel={backLabel}
          searchLabel="Search activity"
          action={
            <Menu
              label="More"
              icon="more"
              placement="bottom-end"
              items={[{ value: 'clear', label: 'Clear history', disabled: history.length === 0 }]}
              onSelect={() => setAsking(true)}
            />
          }
        >
          {isNarrow && summary}
          {apps.length > 1 && (
            <div className="filter">
              <Menu
                label={`Show: ${only ? nameOf(only) : 'All tools'}`}
                className="filter-button"
                items={[
                  { value: '', label: 'All tools', isCurrent: only === undefined },
                  ...apps.map((app) => ({ value: app, label: nameOf(app), isCurrent: app === only })),
                ]}
                onSelect={(value) => setFilter(apps.find((app) => app === value))}
              >
                {only ? nameOf(only) : 'All tools'}
              </Menu>
            </div>
          )}
          <Notices ares={ares} nav={nav} />
          {query && (
            <p className="sr-only" role="status">
              {count(shownNeeds.length + shownHistory.length, 'match', 'matches')}
            </p>
          )}
          {isLoading && <FlpSkeleton size="s" lines={5} className="list-note" />}
          {needGroups.map((group) => {
            const shown = isShown(group.kind) ? matching(group.items) : [];
            const title = kindTitles[group.kind];
            return (
              <div key={group.kind}>
                {shown.length > 0 && (
                  <h2 className="list-label">
                    {title} <span className="list-count">{shown.length}</span>
                  </h2>
                )}
                {list(title, group.items, shown)}
              </div>
            );
          })}
          {ares.alerts.value && isShown('history') && (
            <div ref={past}>
              {(shownHistory.length > 0 || (!query && !only)) && (
                <h2 className="list-label">
                  <span className="grow">History</span>
                  {isNarrow && history.length > 0 && (
                    <FlpButton size="s" variant="text" onClick={() => setAsking(true)}>
                      Clear
                    </FlpButton>
                  )}
                </h2>
              )}
              {list('History', inFilter(history), shownHistory)}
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
      </div>
    </div>
  );
}
