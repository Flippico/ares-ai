import { useCallback, useEffect, useRef, useState } from 'react';

import * as api from './api';
import type { Sent, Session, Sessions } from './api';
import { settle } from './loaded';
import type { Loaded } from './loaded';

const EVERY_MS = 5_000;

// Looks again every few seconds, but only while the page is open and can be seen.
export function useSessions() {
  const [data, setData] = useState<Loaded<Sessions>>({});
  const latest = useRef(0);

  const refresh = useCallback(async () => {
    const current = ++latest.current;
    const next = await settle(api.listSessions());
    if (current === latest.current) setData(next);
    return next.error === undefined;
  }, []);

  useEffect(() => {
    let timer: number | undefined;
    let isMounted = true;
    // The next look starts only after the last one has ended.
    const look = async () => {
      clearTimeout(timer);
      if (!document.hidden) await refresh();
      if (!isMounted) return;
      clearTimeout(timer);
      timer = window.setTimeout(look, EVERY_MS);
    };
    void look();
    document.addEventListener('visibilitychange', look);
    return () => {
      isMounted = false;
      latest.current++;
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', look);
    };
  }, [refresh]);

  return { data, refresh };
}

// Null when nothing was sent yet. Reads again only when the conversation has changed.
export function useSent({ app, id, last }: Session) {
  const [data, setData] = useState<Loaded<Sent | null>>({});
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let isCurrent = true;
    void settle(api.listSent(app, id)).then((next) => {
      if (isCurrent) setData(next);
    });
    return () => {
      isCurrent = false;
    };
  }, [app, id, last, attempt]);
  return { data, retry: () => setAttempt((count) => count + 1) };
}
