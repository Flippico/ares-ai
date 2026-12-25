import { useLayoutEffect, useRef, useState } from 'react';

import type { GlyphState } from './components/StatusGlyph';
import { cancelAll, fade, reducedMotion, sweep, wipe } from './motion';

interface Shown {
  state: GlyphState;
  title: string;
  text?: string;
}

// The view that is going away. It lies on top of the new one until its animation ends.
interface Leaving<V> {
  view: V;
  beam: boolean;
}

function leave<V extends Shown>(from: V, to: V, running?: Leaving<V>): Leaving<V> | undefined {
  if (from.state === 'off' && to.state === 'protected') return { view: from, beam: true };
  if (from.title === to.title || (from.state === 'protected' && to.state === 'protected')) {
    return running;
  }
  // The first load has nothing to fade, and a change during another one shows the new state at once.
  if (from.state === 'loading' || running) return undefined;
  return { view: from, beam: false };
}

// Put `cover` on the old view and `beam` on the beam. Without a beam the change is a crossfade.
export function useLeaving<V extends Shown>(view: V) {
  const [shown, setShown] = useState(view);
  const [leaving, setLeaving] = useState<Leaving<V>>();
  const cover = useRef<HTMLDivElement>(null);
  const beam = useRef<HTMLSpanElement>(null);

  if (view.title !== shown.title || view.text !== shown.text) {
    setShown(view);
    const next = leave(shown, view, leaving);
    if (next !== leaving) setLeaving(next);
  }

  useLayoutEffect(() => {
    if (!leaving || !cover.current) return;
    const animations =
      beam.current && !reducedMotion()
        ? [wipe(cover.current, beam.current, '--scan'), ...sweep(beam.current, '--scan')]
        : [fade(cover.current, 1, 0, '--crossfade')];
    let current = true;
    void Promise.all(animations.map((each) => each.finished)).then(
      () => {
        if (current) setLeaving(undefined);
      },
      () => {},
    );
    return () => {
      current = false;
      cancelAll(animations);
    };
  }, [leaving]);

  return { leaving, cover, beam };
}
