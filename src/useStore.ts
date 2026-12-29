import { useCallback, useRef, useState } from 'react';

import { isDamaged } from './damage';
import { settle } from './loaded';
import type { Loaded } from './loaded';

// Data that every changing command returns in full. `load` must stay the same function.
export function useStore<T>(load: () => Promise<T>) {
  const [data, setData] = useState<Loaded<T>>({});
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const waiting = useRef<Promise<boolean>>(undefined);

  // One call at a time, so quick changes are all saved and an older answer never replaces a newer one.
  const enqueue = useCallback((task: () => Promise<T>) => {
    const result = queue.current.then(() => settle(task()));
    queue.current = result;
    return result;
  }, []);

  // Many requests in a row share the one that hasn't started yet.
  const refresh = useCallback(() => {
    waiting.current ??= enqueue(() => {
      waiting.current = undefined;
      return load();
    }).then((next) => {
      setData(next);
      return next.error === undefined;
    });
    return waiting.current;
  }, [enqueue, load]);

  // Resolves to the error, or to '' when the change is saved.
  const change = useCallback(
    async (task: () => Promise<T>) => {
      const next = await enqueue(task);
      if (next.error === undefined || isDamaged(next.error)) setData(next);
      return next.error ?? '';
    },
    [enqueue],
  );

  return { data, refresh, change };
}
