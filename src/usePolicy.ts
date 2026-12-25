import { useCallback, useRef, useState } from 'react';

import { getPolicy } from './api';
import type { Policy } from './api';
import { isDamaged } from './damage';
import { settle } from './loaded';
import type { Loaded } from './loaded';

export function usePolicy() {
  const [policy, setPolicy] = useState<Loaded<Policy>>({});
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  // One call at a time, so quick changes are all saved and an older answer never replaces a newer one.
  const enqueue = useCallback((task: () => Promise<Policy>) => {
    const result = queue.current.then(() => settle(task()));
    queue.current = result;
    return result;
  }, []);

  const refreshPolicy = useCallback(async () => {
    const next = await enqueue(getPolicy);
    setPolicy(next);
    return next.error === undefined;
  }, [enqueue]);

  // Resolves to the error, or to '' when the change is saved.
  const changePolicy = useCallback(
    async (task: () => Promise<Policy>) => {
      const next = await enqueue(task);
      if (next.error === undefined || isDamaged(next.error)) setPolicy(next);
      return next.error ?? '';
    },
    [enqueue],
  );

  return { policy, refreshPolicy, changePolicy };
}
