import { useEffect, useLayoutEffect, useRef } from 'react';

import { makeRoom } from './motion';

// Animates rows that are new since the last time. `items` is everything there is, not only what is shown.
export function useEntering(items: { id: string }[]) {
  const frame = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const frameHeight = useRef(0);
  const known = useRef<Set<string>>(undefined);
  const entering = useRef<Animation[]>([]);

  useEffect(() => {
    if (!frame.current) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) frameHeight.current = entry.contentRect.height;
    });
    observer.observe(frame.current);
    return () => observer.disconnect();
  }, []);

  useLayoutEffect(() => {
    const before = known.current;
    known.current = new Set(items.map(({ id }) => id));
    if (!before || !frame.current || !list.current) return;
    const rows = [...list.current.children] as HTMLElement[];
    const added = rows.filter((row) => !before.has(row.dataset.id ?? ''));
    if (added.length === 0) return;
    entering.current = makeRoom(
      frame.current,
      list.current,
      added,
      frameHeight.current,
      entering.current,
    );
  }, [items]);

  return { frame, list };
}
