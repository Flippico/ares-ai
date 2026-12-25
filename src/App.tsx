import { FlpAlert } from '@flippico/design-system/alert';
import { useCallback, useEffect, useRef, useState } from 'react';

import { clearAlerts, getStatus, listAlerts, onAlert, setBlocking, setProtection } from './api';
import type { Alert, Status } from './api';
import { AlertList } from './components/AlertList';
import { CheckText } from './components/CheckText';
import { Protection } from './components/Protection';
import { settle } from './loaded';
import type { Loaded } from './loaded';

function announcement({ action, findings, project }: Alert) {
  const labels = [...new Set(findings.map((finding) => finding.label))].join(', ');
  const outcome = action === 'blocked' ? 'Prompt blocked' : 'Prompt sent with a warning';
  return `${outcome}${project && ` in ${project}`}: ${labels}.`;
}

export function App() {
  const [status, setStatus] = useState<Loaded<Status>>({});
  const [alerts, setAlerts] = useState<Loaded<Alert[]>>({});
  const [failure, setFailure] = useState('');
  const [news, setNews] = useState({ id: '', text: '' });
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
      if (mounted) void refresh();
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
  }, [refresh]);

  const run = async (action: () => Promise<void>) => {
    if (running.current) return false;
    running.current = true;
    setFailure('');
    try {
      await action();
      return true;
    } catch (reason) {
      setFailure(String(reason));
      return false;
    } finally {
      running.current = false;
      void refresh();
    }
  };

  const retry = async () => {
    const loaded = await refresh();
    if (!loaded) setNews({ id: `retry-${Date.now()}`, text: 'Still not working.' });
    return loaded;
  };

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
      <Protection
        status={status}
        onRetry={retry}
        onProtection={(on) => run(async () => setStatus({ value: await setProtection(on) }))}
        onBlocking={(on) => run(async () => setStatus({ value: await setBlocking(on) }))}
      />
      <AlertList
        alerts={alerts}
        onRetry={retry}
        onClear={() =>
          run(async () => {
            await clearAlerts();
            setAlerts({ value: [] });
            setNews({ id: `cleared-${Date.now()}`, text: 'Alerts cleared.' });
          })
        }
      />
      <CheckText />
    </main>
  );
}
