import { useCallback, useEffect, useRef, useState } from 'react';

import { listSkills, openSkills, scanSkills } from './api';
import { isDamaged } from './damage';
import { lookSummary } from './skills';
import { useStore } from './useStore';

export function useSkills(announce: (text: string) => void, setFailure: (text: string) => void) {
  const { data, refresh, change } = useStore(listSkills);
  const [scanRequested, setScanRequested] = useState(false);
  // Stays known when the list can't be loaded any more.
  const [enabled, setEnabled] = useState<boolean>();
  const isOn = data.value && data.value.enabled && data.value.licensed;
  if (isOn !== undefined && isOn !== enabled) setEnabled(isOn);
  const wasOpened = useRef(false);
  const isShown = useRef(false);
  const wasScanning = useRef(false);

  // Called when the list of skills appears. Returns what to call when it goes away.
  const show = useCallback(() => {
    isShown.current = true;
    if (!wasOpened.current) {
      wasOpened.current = true;
      openSkills().then(refresh, () => {
        wasOpened.current = false;
      });
    }
    return () => {
      isShown.current = false;
    };
  }, [refresh]);

  const isLicensed = data.value?.licensed ?? true;
  const scan = async () => {
    if (!isLicensed) {
      announce('Your license doesn’t allow skill checks right now.');
      return;
    }
    setScanRequested(true);
    let failed = false;
    try {
      await scanSkills();
      setFailure('');
    } catch (reason) {
      failed = true;
      if (!isDamaged(String(reason))) setFailure(String(reason));
    }
    await refresh();
    // A scan that failed must not be announced as finished.
    if (failed) wasScanning.current = false;
    setScanRequested(false);
  };

  const scanning = scanRequested || (data.value?.scanning ?? false);
  useEffect(() => {
    // Outside the list a scan ends silently, so its number is not heard before anyone asked for it.
    if (wasScanning.current && !scanning && data.value && isShown.current) {
      announce(`Skill check finished. ${lookSummary(data.value.skills)}.`);
    }
    wasScanning.current = scanning;
  }, [announce, data, scanning]);

  return { data, refresh, change, enabled, scanning, show, scan };
}
