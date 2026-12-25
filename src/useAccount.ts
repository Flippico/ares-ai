import { useState } from 'react';

import { problemTexts } from './account';
import * as api from './api';
import type { Account, KeyResult, SignOutResult } from './api';
import { useStore } from './useStore';

// The account, the license and what starts at login.
export function useAccount(announce: (text: string) => void, setFailure: (error: string) => void) {
  const { data, refresh, change } = useStore(api.getAccount);
  const { data: startup, refresh: refreshStartup, change: changeStartup } = useStore(api.getStartup);
  const [isEnteringKey, setIsEnteringKey] = useState(false);
  const [dismissed, setDismissed] = useState<string[]>([]);

  const applied = async (task: () => Promise<Account>) => {
    const error = await change(task);
    setFailure(error);
    return error === '';
  };
  const run = async (task: () => Promise<unknown>) => {
    try {
      await task();
      setFailure('');
      return true;
    } catch (error) {
      setFailure(String(error));
      return false;
    }
  };

  return {
    ...data,
    refresh,
    startup,
    refreshStartup,
    isEnteringKey,
    enterKeyScreen: setIsEnteringKey,
    // The offers that were closed. They show again after the next start.
    dismissed,
    dismiss: (offer: string) => setDismissed((current) => [...current, offer]),
    signIn: () => applied(api.startSignIn),
    cancelSignIn: () => applied(api.cancelSignIn),
    removeMac: (number: number) => applied(() => api.removeMac(number)),
    // Resolves to what is wrong, or to ''.
    connect: async () => {
      const answer: { account?: Account } = {};
      const error = await change(async () => (answer.account = await api.refreshLicense()));
      if (error) return error;
      const problem = answer.account?.refreshProblem;
      if (problem) return problemTexts[problem];
      announce('Ares AI has connected.');
      return '';
    },
    rename: (name: string) => change(() => api.setDeviceName(name)),
    enterKey: async (key: string, replace: boolean) => {
      const answer: { result?: KeyResult } = {};
      const error = await change(async () => {
        const result = await api.enterLicenseKey(key, replace);
        answer.result = result;
        return result.kind === 'accepted' ? result.account : api.getAccount();
      });
      return { error, kind: answer.result?.kind };
    },
    signOut: async (evenOffline: boolean) => {
      const answer: { result?: SignOutResult } = {};
      const isDone = await applied(async () => {
        const result = await api.signOut(evenOffline);
        answer.result = result;
        return result.kind === 'not-reached' ? api.getAccount() : result.account;
      });
      return isDone ? answer.result?.kind : undefined;
    },
    copyKey: async () => {
      const isCopied = await run(api.copyLicenseKey);
      if (isCopied) announce('License key copied.');
      return isCopied;
    },
    openRenewPage: () => run(api.openRenewPage),
    openSupportPage: () => run(api.openSupportPage),
    setAtLogin: async (atLogin: boolean) => {
      const error = await changeStartup(() => api.setStartup(atLogin));
      setFailure(error);
      return error === '';
    },
  };
}

export type AccountStore = ReturnType<typeof useAccount>;
