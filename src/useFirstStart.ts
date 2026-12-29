import { useEffect, useState } from 'react';

import { isOff } from './apps';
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

export type FirstStep = 'welcome' | 'apps' | 'skills';

// The first start is over once protection was on, or when something shows that the app was used before.
export function useFirstStart({ apps, alerts }: Ares) {
  const [step, setStep] = useState<FirstStep | 'done' | undefined>(() =>
    wasStarted() ? 'done' : undefined,
  );
  const isKnown = apps.value !== undefined && alerts.value !== undefined;
  const isNew =
    alerts.value?.length === 0 && (apps.value?.every((app) => !app.found || isOff(app) || app.protection === 'too-old') ?? false);

  useEffect(() => {
    if (step !== undefined || !isKnown) return;
    if (!isNew) remember();
    setStep(isNew ? 'welcome' : 'done');
  }, [step, isKnown, isNew]);

  const hasFailed = apps.error !== undefined || alerts.error !== undefined;
  return {
    // Nothing is shown until it is clear which screen comes first.
    isDeciding: step === undefined && !hasFailed,
    step: step === 'done' ? undefined : step,
    choose: () => setStep('apps'),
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
