import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import * as api from './api';
import type { Alert, App, AppId, Approval, Choice, SkillMode, Status, Target } from './api';
import { isLeftOut, withLicense } from './account';
import { isActive, isOff, isWorking, namesOf, problemOf } from './apps';
import { isDamaged } from './damage';
import { announcement } from './describe';
import { settle } from './loaded';
import { lastProtected, rememberProtected } from './lastProtected';
import type { Loaded } from './loaded';
import { describeProtection, isOnlyRepair } from './protection';
import { countReplaced } from './replaced';
import { count } from './skills';
import { useAccount } from './useAccount';
import { useSkills } from './useSkills';
import { useStore } from './useStore';

// Everything the app knows, and everything it can change.
export function useAres() {
  const [status, setStatus] = useState<Loaded<Status>>({});
  const [alerts, setAlerts] = useState<Loaded<Alert[]>>({});
  const [tokenPages, setTokenPages] = useState<string[]>([]);
  const [failure, setFailure] = useState('');
  const [success, setSuccess] = useState('');
  const [news, setNews] = useState({ id: '', text: '' });
  const announce = useCallback((text: string, id = `${Date.now()}`) => setNews({ id, text }), []);

  const { data: policy, refresh: refreshPolicy, change: changePolicy } = useStore(api.getPolicy);
  const { data: listed, refresh: refreshApps, change: changeApps } = useStore(api.listApps);
  const account = useAccount(announce, setFailure);
  const { refresh: refreshAccount, refreshStartup } = account;
  const apps = useMemo(
    // Until the license is known, nothing may look protected.
    () => ({
      ...listed,
      value:
        listed.value && (account.value || account.error !== undefined)
          ? withLicense(listed.value, account.value)
          : undefined,
    }),
    [listed, account.value, account.error],
  );
  const names = useRef(namesOf());
  names.current = namesOf(apps.value);
  const skillStore = useSkills(announce, setFailure);
  const { refresh: refreshSkills, change: changeSkills } = skillStore;
  const latest = useRef(0);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const refresh = useCallback(async () => {
    const current = ++latest.current;
    const [nextStatus, nextAlerts] = await Promise.all([
      settle(api.getStatus()),
      settle(api.listAlerts()),
    ]);
    if (current === latest.current) {
      setStatus(nextStatus);
      setAlerts(nextAlerts);
    }
    return nextStatus.error === undefined && nextAlerts.error === undefined;
  }, []);

  useEffect(() => {
    let mounted = true;
    const update = () => {
      if (!mounted) return;
      void refresh();
      void refreshPolicy();
      void refreshSkills();
      void refreshApps();
      void refreshAccount();
      void refreshStartup();
    };
    const stopAlerts = api
      .onAlert((alert) => {
        if (!mounted) return;
        announce(announcement(alert, names.current(alert.app)), alert.id);
        update();
      })
      .catch(() => () => {});
    const stopSkills = api
      .onSkillsChanged(() => {
        if (mounted) void refreshSkills();
      })
      .catch(() => () => {});
    const stopAccount = api
      .onAccountChanged(() => {
        if (!mounted) return;
        void refreshAccount();
        // The list of known skills and the numbers of approvals come with it.
        void refreshSkills();
      })
      .catch(() => () => {});
    const listening = Promise.all([stopAlerts, stopSkills, stopAccount]);
    void listening.then(update);
    api.tokenPages().then(
      (kinds) => mounted && setTokenPages(kinds),
      () => {},
    );
    window.addEventListener('focus', update);
    return () => {
      mounted = false;
      latest.current++;
      void listening.then((stops) => stops.forEach((unlisten) => unlisten()));
      window.removeEventListener('focus', update);
    };
  }, [announce, refresh, refreshAccount, refreshApps, refreshPolicy, refreshSkills, refreshStartup]);

  const attempt = async (action: () => Promise<void>) => {
    setFailure('');
    try {
      await action();
      return true;
    } catch (reason) {
      const error = String(reason);
      if (isDamaged(error)) {
        setStatus({ error });
        void refreshPolicy();
        void refreshSkills();
      } else {
        setFailure(error);
      }
      return false;
    } finally {
      void refresh();
    }
  };

  // One change at a time, so that a second quick one is saved too and not dropped.
  const run = (action: () => Promise<void>) => {
    const result = queue.current.then(() => attempt(action));
    queue.current = result;
    return result;
  };

  const orStillFailing = async (loading: Promise<boolean>) => {
    const loaded = await loading;
    if (!loaded) announce('Still not working.');
    return loaded;
  };

  const reset = async () => {
    let loaded = false;
    await run(async () => {
      await api.resetDamaged();
      const results = await Promise.all([refresh(), refreshApps(), refreshPolicy(), refreshSkills()]);
      loaded = await orStillFailing(Promise.resolve(results.every(Boolean)));
      if (loaded) announce('The damaged settings were replaced.');
    });
    return loaded;
  };

  // Both take a change that resolves to its error, or to ''.
  const settled = useCallback(
    async (change: Promise<string>) => {
      const error = await change;
      if (isDamaged(error)) void refresh();
      return error;
    },
    [refresh],
  );
  const applied = useCallback(
    async (change: Promise<string>) => {
      const error = await settled(change);
      setFailure(isDamaged(error) ? '' : error);
      return error === '';
    },
    [settled],
  );

  // A problem with one app doesn't stop the rest, so each app says what went wrong.
  const changeProtection = async (ids: AppId[], on: boolean) => {
    let next: App[] = [];
    const isSaved = await applied(changeApps(async () => (next = await api.setAppProtection(ids, on))));
    const problems = next.flatMap(({ id, error }) => (error !== null && ids.includes(id) ? [error] : []));
    if (problems.length > 0) setFailure(problems.join(' '));
    if (on && isActive(next)) rememberProtected([]);
    return { next, isDone: isSaved && problems.length === 0 };
  };
  const protect = async (ids: AppId[], on: boolean) => (await changeProtection(ids, on)).isDone;
  // All found apps at once. An app that needs the user's approval can't be helped by turning it on again.
  const protectAll = async (on: boolean) => {
    const found = apps.value?.filter((app) => app.found) ?? [];
    const last = lastProtected();
    const isLast = ({ id }: App) => last.includes(id);
    const isMeant = (app: App) => {
      if (!on) return app.protection !== 'off';
      if (app.hooksManaged) return false;
      if (isOnlyRepair(found)) return problemOf(app) === 'repair';
      if (found.every(isOff) && found.some(isLast)) return isLast(app);
      return !isWorking(app) && app.protection !== 'needs-approval';
    };
    const ids = found.filter(isMeant).map(({ id }) => id);
    if (!on) rememberProtected(ids);
    const { next, isDone } = await changeProtection(ids, on);
    // The switch stays on when at least one app is protected.
    return isDone || (on && isActive(next));
  };
  // Like turning it off, but nothing is remembered.
  const removeAll = async () => {
    const isDone = await protectAll(false);
    rememberProtected([]);
    if (isDone) setSuccess('Ares AI was removed from your AI tools.');
    return isDone;
  };

  // Resolves to the error, or to '', so that it can be shown where the choice was made.
  const choose = useCallback(
    (target: Target, choice: Choice) => settled(changePolicy(() => api.setChoice(target, choice))),
    [settled, changePolicy],
  );
  const approve = useCallback(
    async (items: Approval[]) => {
      const saved = await applied(changeSkills(() => api.approveSkills(items)));
      if (saved) announce(`${count(items.length, 'skill', 'skills')} approved.`);
      return saved;
    },
    [announce, applied, changeSkills],
  );

  return {
    status,
    alerts,
    policy,
    skills: skillStore.data,
    skillChecks: skillStore.enabled,
    scanning: skillStore.scanning,
    tokenPages,
    failure,
    news,
    announce,
    dismissFailure: () => setFailure(''),
    replaces: status.value?.replaces === true && status.value.masking && !isLeftOut(account.value, 'masking'),
    blocks: status.value?.replaces === true && status.value.blocking === true && !isLeftOut(account.value, 'prompt_blocking'),
    replaced: alerts.value && countReplaced(alerts.value),
    success,
    dismissSuccess: () => setSuccess(''),
    account,
    apps,
    protection: describeProtection(status, apps, lastProtected(), account),
    retryStatus: () =>
      orStillFailing(Promise.all([refresh(), refreshApps(), refreshAccount()]).then((results) => results.every(Boolean))),
    retryApps: () => orStillFailing(refreshApps()),
    // Says so when nothing has changed, because then nothing on the screen does.
    checkApp: async ({ id, name }: App) => {
      const next = await settle(api.listApps());
      const app = next.value?.find((each) => each.id === id);
      const isSame = app !== undefined && (!app.found || app.hooksManaged || problemOf(app) !== undefined);
      if (isSame) announce(`${name} is still not ${app.found ? 'protected' : 'found'}.`);
      await refreshApps();
      return !isSame;
    },
    retryPolicy: () => orStillFailing(refreshPolicy()),
    retrySkills: () => orStillFailing(refreshSkills()),
    reset,
    protect,
    protectAll,
    removeAll,
    showAppSettings: (id: AppId) => run(async () => void (await api.showAppSettings(id))),
    setBlocking: (on: boolean) => run(async () => setStatus({ value: await api.setBlocking(on) })),
    setMasking: (on: boolean) => run(async () => setStatus({ value: await api.setMasking(on) })),
    // Resolves to whether every value will be replaced, or to nothing when it wasn't saved.
    setReal: async (id: string, on: boolean) => {
      let isKnown: boolean | undefined;
      await run(async () => void (isKnown = await api.setReal(id, on)));
      return isKnown;
    },
    forgetRealValues: () => run(async () => setStatus({ value: await api.forgetRealValues() })),
    setReplaces: (on: boolean) => run(async () => setStatus({ value: await api.setReplaces(on) })),
    setMessages: (on: boolean) => run(async () => setStatus({ value: await api.setMessages(on) })),
    // `leave` runs once the alerts are cleared, before they go from the list.
    clearHistory: (leave: () => Promise<void>) =>
      run(async () => {
        await api.clearAlerts();
        await leave();
        await refresh();
        announce('History cleared.');
      }),
    // Marks the alerts as done first, so that one that arrives in the meantime stays.
    clearAll: (ids: string[], leave: () => Promise<void>) =>
      run(async () => {
        await api.markAlertsDone(ids);
        await api.clearAlerts();
        await leave();
        await refresh();
        announce('All alerts cleared.');
      }),
    markDone: (ids: string[]) =>
      run(async () => {
        await api.markAlertsDone(ids);
        const marked = (alert: Alert) => (ids.includes(alert.id) ? { ...alert, done: true } : alert);
        setAlerts(({ value, error }) => ({ value: value?.map(marked), error }));
        announce('Marked as done. It is in History now.');
      }),
    openTokenPage: (kind: string) => run(() => api.openTokenPage(kind)),
    setRules: (on: boolean) => applied(changePolicy(() => api.setPolicyEnabled(on))),
    choose,
    showSkills: skillStore.show,
    scan: skillStore.scan,
    setSkillChecks: (on: boolean) => applied(changeSkills(() => api.setSkillChecks(on))),
    setSkillMode: (mode: SkillMode) => applied(changeSkills(() => api.setSkillMode(mode))),
    setShareApprovals: (on: boolean) => applied(changeSkills(() => api.setShareApprovals(on))),
    turnOffSkill: (id: string, off: boolean) =>
      applied(changeSkills(() => api.turnOffSkill(id, off))),
    approve,
  };
}

export type Ares = ReturnType<typeof useAres>;
