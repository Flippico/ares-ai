import { useEffect, useState } from 'react';

import { countReplaced } from './api';
import type { Replaced } from './api';

const PAUSE = 3000;

// A value that is replaced again causes no alert, so the counter looks for itself.
export function useReplaced() {
  const [replaced, setReplaced] = useState<Replaced>();
  useEffect(() => {
    let mounted = true;
    const look = () => {
      if (document.hidden) return;
      countReplaced().then(
        (next) => {
          if (!mounted) return;
          setReplaced((last) => (last?.total === next.total && last.day === next.day ? last : next));
        },
        () => {},
      );
    };
    look();
    const timer = setInterval(look, PAUSE);
    return () => {
      mounted = false;
      clearInterval(timer);
    };
  }, []);
  return replaced;
}
