import { useCallback, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';

import type { GroupId } from './targets';

export type Page = 'activity' | 'sessions' | 'apps' | GroupId | 'check' | 'settings';

export const pageTitles: Record<Page, string> = {
  activity: 'Activity',
  sessions: 'Live traffic',
  apps: 'AI tools',
  skills: 'Skills',
  commands: 'Commands',
  files: 'Folders',
  services: 'Connected services',
  tools: 'Other actions',
  check: 'Check a text',
  settings: 'Settings',
};

export interface Place {
  page: Page;
  // Activity as a list, also when nothing needs the user.
  history?: boolean;
  item?: string;
  // The item was picked for the wide window, so the small one still shows the list.
  isPicked?: boolean;
  // What had focus when this place was opened.
  opener?: string;
}

const ROOT: Place = { page: 'activity' };
const narrow = window.matchMedia('(max-width: 959px)');

export const useNarrow = () =>
  useSyncExternalStore(
    (changed) => {
      narrow.addEventListener('change', changed);
      return () => narrow.removeEventListener('change', changed);
    },
    () => narrow.matches,
  );

const isSameList = (a: Place, b: Place) =>
  a.page === b.page && (a.history ?? false) === (b.history ?? false);

const find = (attribute: string, value: string) =>
  document.querySelector<HTMLElement>(`[${attribute}="${CSS.escape(value)}"]`);

// A component of the design system can take focus only after it has rendered.
function focusOn(element: HTMLElement & { updateComplete?: Promise<unknown> }, options?: FocusOptions) {
  if (element.updateComplete) void element.updateComplete.then(() => element.focus(options));
  else element.focus(options);
}

export function focusHeading() {
  const heading = find('data-heading', 'item') ?? find('data-heading', 'page');
  if (heading) focusOn(heading, { preventScroll: true });
}

// For a button that goes away once it has worked.
export const thenFocusHeading = (action: Promise<boolean>) =>
  void action.then((worked) => {
    if (worked) setTimeout(focusHeading);
  });

export function useNav(isNarrow: boolean) {
  const [stack, setStack] = useState<Place[]>([ROOT]);
  const [search, setSearch] = useState<string>();
  const focus = useRef<{ key?: string }>(undefined);

  const place = stack.at(-1) ?? ROOT;
  // In the wide window the list and its item are one screen.
  const previous = stack.findLastIndex(
    (each, index) => index < stack.length - 1 && (isNarrow || !isSameList(each, place)),
  );

  const go = useCallback((page: Page) => {
    setSearch(undefined);
    setStack([{ page }]);
  }, []);

  const open = useCallback((next: Place) => {
    const opener = document.activeElement?.closest<HTMLElement>('[data-key]')?.dataset.key;
    focus.current = {};
    setSearch(undefined);
    setStack((current) => [...current, { ...next, opener }]);
  }, []);

  const select = useCallback((item: string | undefined, isPicked = false) => {
    setStack((current) => [...current.slice(0, -1), { ...(current.at(-1) ?? ROOT), item, isPicked }]);
  }, []);

  // Selects an item from inside another one, so focus goes along.
  const reveal = useCallback(
    (item: string) => {
      focus.current = {};
      select(item);
    },
    [select],
  );

  const back = useCallback(() => {
    if (previous < 0) return;
    focus.current = { key: stack[previous + 1]?.opener };
    setSearch(undefined);
    setStack(stack.slice(0, previous + 1));
  }, [previous, stack]);

  const home = useCallback(() => {
    focus.current = {};
    setSearch(undefined);
    setStack([ROOT]);
  }, []);

  useLayoutEffect(() => {
    const request = focus.current;
    if (!request) return;
    focus.current = undefined;
    const opener = request.key === undefined ? null : find('data-key', request.key);
    if (opener) focusOn(opener);
    else focusHeading();
  }, [stack]);

  return useMemo(
    () => ({
      place,
      previous: previous < 0 ? undefined : stack[previous],
      search,
      setSearch,
      go,
      open,
      select,
      reveal,
      back,
      home,
    }),
    [place, previous, stack, search, go, open, select, reveal, back, home],
  );
}

export type Nav = ReturnType<typeof useNav>;
