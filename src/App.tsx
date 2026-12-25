import { FlpAlert } from '@flippico/design-system/alert';
import { FlpTab, FlpTabPanel, FlpTabs } from '@flippico/design-system/tabs';
import { useCallback, useEffect, useRef, useState } from 'react';

import {
  clearAlerts,
  getStatus,
  listAlerts,
  onAlert,
  resetDamaged,
  setBlocking,
  setChoice,
  setMasking,
  setPolicyEnabled,
  setProtection,
} from './api';
import type { Alert, Choice, Policy, Status, Target } from './api';
import { AlertList } from './components/AlertList';
import { CheckText } from './components/CheckText';
import { Protection } from './components/Protection';
import { Tools } from './components/Tools';
import { isDamaged } from './damage';
import { announcement } from './describe';
import { settle } from './loaded';
import type { Loaded } from './loaded';
import { usePolicy } from './usePolicy';

export function App() {
  const [status, setStatus] = useState<Loaded<Status>>({});
  const [alerts, setAlerts] = useState<Loaded<Alert[]>>({});
  const [failure, setFailure] = useState('');
  const [news, setNews] = useState({ id: '', text: '' });
  const { policy, refreshPolicy, changePolicy } = usePolicy();
  const main = useRef<HTMLElement>(null);
  const latest = useRef(0);
  const running = useRef(false);

  const refresh = useCallback(async () => {
    const current = ++latest.current;
    const [nextStatus, nextAlerts] = await Promise.all([settle(getStatus()), settle(listAlerts())]);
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
    };
    const stop = onAlert((alert) => {
      if (!mounted) return;
      setNews({ id: alert.id, text: announcement(alert) });
      update();
    }).catch(() => () => {});
    void stop.then(update);
    window.addEventListener('focus', update);
    return () => {
      mounted = false;
      latest.current++;
      void stop.then((unlisten) => unlisten());
      window.removeEventListener('focus', update);
    };
  }, [refresh, refreshPolicy]);

  const run = async (action: () => Promise<void>) => {
    if (running.current) return false;
    running.current = true;
    setFailure('');
    try {
      await action();
      return true;
    } catch (reason) {
      const error = String(reason);
      if (isDamaged(error)) {
        setStatus({ error });
        void refreshPolicy();
      } else {
        setFailure(error);
      }
      return false;
    } finally {
      running.current = false;
      void refresh();
    }
  };

  const orStillFailing = async (loading: Promise<boolean>) => {
    const loaded = await loading;
    if (!loaded) setNews({ id: `retry-${Date.now()}`, text: 'Still not working.' });
    return loaded;
  };
  const retry = () => orStillFailing(refresh());

  const reset = async () => {
    let loaded = false;
    await run(async () => {
      await resetDamaged();
      const results = await Promise.all([refresh(), refreshPolicy()]);
      loaded = await orStillFailing(Promise.resolve(results.every(Boolean)));
      if (loaded) setNews({ id: `reset-${Date.now()}`, text: 'The damaged settings were replaced.' });
    });
    return loaded;
  };

  const tryPolicy = useCallback(
    async (task: () => Promise<Policy>) => {
      const error = await changePolicy(task);
      if (isDamaged(error)) void refresh();
      return error;
    },
    [changePolicy, refresh],
  );
  const applyToPolicy = useCallback(
    async (task: () => Promise<Policy>) => {
      const error = await tryPolicy(task);
      setFailure(isDamaged(error) ? '' : error);
      return error === '';
    },
    [tryPolicy],
  );
  const choose = useCallback(
    (target: Target, choice: Choice) => applyToPolicy(() => setChoice(target, choice)),
    [applyToPolicy],
  );

  return (
    <main className="app" ref={main} tabIndex={-1}>
      <p className="sr-only" role="status">
        {news.text && <span key={news.id}>{news.text}</span>}
      </p>
      {failure && (
        <div className="failure">
          <FlpAlert
            open
            closable
            size="s"
            variant="warning"
            heading="That didn’t work"
            closeLabel="Dismiss"
            onFlpRequestClose={(event) => {
              event.preventDefault();
              setFailure('');
              main.current?.focus({ preventScroll: true });
            }}
          >
            {failure}
          </FlpAlert>
        </div>
      )}
      <FlpTabs defaultValue="protection" variant="line" label="Views">
        <FlpTab value="protection">Protection</FlpTab>
        <FlpTab value="tools">Skills and tools</FlpTab>
        <FlpTabPanel value="protection" keepMounted>
          <div className="view">
            <Protection
              status={status}
              onRetry={retry}
              onReset={reset}
              onProtection={(on) => run(async () => setStatus({ value: await setProtection(on) }))}
              onBlocking={(on) => run(async () => setStatus({ value: await setBlocking(on) }))}
              onMasking={(on) => run(async () => setStatus({ value: await setMasking(on) }))}
            />
            <AlertList
              alerts={alerts}
              onRetry={retry}
              onClear={(leave) =>
                run(async () => {
                  await clearAlerts();
                  await leave();
                  setAlerts({ value: [] });
                  setNews({ id: `cleared-${Date.now()}`, text: 'Alerts cleared.' });
                })
              }
            />
            <CheckText />
          </div>
        </FlpTabPanel>
        <FlpTabPanel value="tools">
          <Tools
            policy={policy}
            status={status}
            onRetry={() => orStillFailing(refreshPolicy())}
            onReset={reset}
            onEnabled={(on) => applyToPolicy(() => setPolicyEnabled(on))}
            onChoice={choose}
            onAdd={(target, choice) => tryPolicy(() => setChoice(target, choice))}
          />
        </FlpTabPanel>
      </FlpTabs>
    </main>
  );
}
