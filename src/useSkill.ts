import { useCallback, useEffect, useRef, useState } from 'react';

import { getSkill } from './api';
import type { SkillDetail, Skills } from './api';
import { settle } from './loaded';
import type { Loaded } from './loaded';

// Loads one skill, and again whenever the list is loaded.
export function useSkill(id: string, list: Skills) {
  const [detail, setDetail] = useState<Loaded<SkillDetail>>({});
  // The files changed while the skill was open.
  const [isReplaced, setIsReplaced] = useState(false);
  const shown = useRef<string | null>(undefined);
  const latest = useRef(0);

  const load = useCallback(async () => {
    const current = ++latest.current;
    const next = await settle(getSkill(id));
    if (current !== latest.current) return false;
    if (next.value) {
      const { checksum } = next.value;
      if (shown.current !== undefined && shown.current !== checksum) setIsReplaced(true);
      shown.current = checksum;
    }
    setDetail(next);
    return next.error === undefined;
  }, [id]);

  useEffect(() => {
    void load();
    return () => {
      latest.current++;
    };
  }, [load, list]);

  return { ...detail, isReplaced, load, seen: () => setIsReplaced(false) };
}
