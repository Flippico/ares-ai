import { useEffect, useState } from 'react';

import type { Ares } from './useAres';

const KEY = 'ares.started';

function wasStarted() {
  try {
    return localStorage.getItem(KEY) !== null;
  } catch {
    return true;
  }
}

function remember() {
  try {
    localStorage.setItem(KEY, '1');
  } catch {
    // Then the welcome shows again, which does no harm.
  }
}

export type FirstStep = 'welcome' | 'skills';

// The first start is over once protection was on, or when something shows that the app was used before.
export function useFirstStart({ status, alerts }: Ares) {
  const [step, setStep] = useState<FirstStep | 'done' | undefined>(() =>
    wasStarted() ? 'done' : undefined,
  );
  const isKnown = status.value !== undefined && alerts.value !== undefined;
  const isNew = status.value?.protection === 'off' && alerts.value?.length === 0;

  useEffect(() => {
    if (step !== undefined || !isKnown) return;
    if (!isNew) remember();
    setStep(isNew ? 'welcome' : 'done');
  }, [step, isKnown, isNew]);

  const hasFailed = status.error !== undefined || alerts.error !== undefined;
  return {
    // Nothing is shown until it is clear which screen comes first.
    isDeciding: step === undefined && !hasFailed,
    step: step === 'done' ? undefined : step,
    next: () => {
      remember();
      setStep('skills');
    },
    finish: () => {
      remember();
      setStep('done');
    },
  };
}
