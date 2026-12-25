import { FlpAlert } from '@flippico/design-system/alert';
import { FlpTab, FlpTabPanel, FlpTabs } from '@flippico/design-system/tabs';
import { useCallback, useEffect, useRef, useState } from 'react';

import {
  approveSkills,
  clearAlerts,
  getPolicy,
  getStatus,
  listAlerts,
  listSkills,
  onAlert,
  onSkillsChanged,
  openSkills,
  resetDamaged,
  scanSkills,
  setBlocking,
  setChoice,
  setMasking,
  setPolicyEnabled,
  setProtection,
  setSkillChecks,
  setSkillMode,
  turnOffSkill,
} from './api';
import type { Alert, Approval, Choice, Status, Target } from './api';
import { AlertList } from './components/AlertList';
import { CheckText } from './components/CheckText';
import { Protection } from './components/Protection';
import { SkillCheck } from './components/SkillCheck';
import { Tools } from './components/Tools';
import { isDamaged } from './damage';
import { announcement } from './describe';
import { settle } from './loaded';
import type { Loaded } from './loaded';
import { count, lookSummary } from './skills';
import { useStore } from './useStore';

export function App() {
  const [status, setStatus] = useState<Loaded<Status>>({});
  const [alerts, setAlerts] = useState<Loaded<Alert[]>>({});
  const [failure, setFailure] = useState('');
  const [news, setNews] = useState({ id: '', text: '' });
  const { data: policy, refresh: refreshPolicy, change: changePolicy } = useStore(getPolicy);
  const { data: skills, refresh: refreshSkills, change: changeSkills } = useStore(listSkills);
  const [scanRequested, setScanRequested] = useState(false);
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
      void refreshSkills();
    };
    const stopAlerts = onAlert((alert) => {
      if (!mounted) return;
      setNews({ id: alert.id, text: announcement(alert) });
      update();
    }).catch(() => () => {});
    const stopSkills = onSkillsChanged(() => {
      if (mounted) void refreshSkills();
    }).catch(() => () => {});
    const listening = Promise.all([stopAlerts, stopSkills]);
    void listening.then(update);
    window.addEventListener('focus', update);
    return () => {
      mounted = false;
      latest.current++;
      void listening.then((stops) => stops.forEach((unlisten) => unlisten()));
      window.removeEventListener('focus', update);
    };
  }, [refresh, refreshPolicy, refreshSkills]);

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
        void refreshSkills();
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
      const results = await Promise.all([refresh(), refreshPolicy(), refreshSkills()]);
      loaded = await orStillFailing(Promise.resolve(results.every(Boolean)));
      if (loaded) setNews({ id: `reset-${Date.now()}`, text: 'The damaged settings were replaced.' });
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
  const choose = useCallback(
    (target: Target, choice: Choice) => applied(changePolicy(() => setChoice(target, choice))),
    [applied, changePolicy],
  );
  const approve = useCallback(
    async (items: Approval[]) => {
      const saved = await applied(changeSkills(() => approveSkills(items)));
      if (saved) {
        const text = `${count(items.length, 'skill', 'skills')} approved.`;
        setNews({ id: `approved-${Date.now()}`, text });
      }
      return saved;
    },
    [applied, changeSkills],
  );

  const skillsOpened = useRef(false);
  const skillsShown = useRef(false);
  const showSkills = useCallback(() => {
    skillsShown.current = true;
    if (!skillsOpened.current) {
      skillsOpened.current = true;
      openSkills().catch(() => {
        skillsOpened.current = false;
      });
    }
    return () => {
      skillsShown.current = false;
    };
  }, []);

  const wasScanning = useRef(false);
  const scan = async () => {
    setScanRequested(true);
    let failed = false;
    try {
      await scanSkills();
      setFailure('');
    } catch (reason) {
      failed = true;
      if (!isDamaged(String(reason))) setFailure(String(reason));
    }
    await refreshSkills();
    // A scan that failed must not be announced as finished.
    if (failed) wasScanning.current = false;
    setScanRequested(false);
  };
  const scanning = scanRequested || (skills.value?.scanning ?? false);
  useEffect(() => {
    // Outside the view a scan ends silently, so its number is not heard before anyone asked for it.
    if (wasScanning.current && !scanning && skills.value && skillsShown.current) {
      const text = `Skill check finished. ${lookSummary(skills.value.skills)}.`;
      setNews({ id: `scanned-${Date.now()}`, text });
    }
    wasScanning.current = scanning;
  }, [scanning, skills]);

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
        <FlpTab value="skills">Skill check</FlpTab>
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
            onEnabled={(on) => applied(changePolicy(() => setPolicyEnabled(on)))}
            onChoice={choose}
            onAdd={(target, choice) => settled(changePolicy(() => setChoice(target, choice)))}
          />
        </FlpTabPanel>
        <FlpTabPanel value="skills">
          <SkillCheck
            skills={skills}
            status={status}
            scanning={scanning}
            onShow={showSkills}
            onRetry={() => orStillFailing(refreshSkills())}
            onReset={reset}
            onScan={() => void scan()}
            onEnabled={(on) => applied(changeSkills(() => setSkillChecks(on)))}
            onMode={(mode) => applied(changeSkills(() => setSkillMode(mode)))}
            onApprove={approve}
            onTurnOff={(id, off) => applied(changeSkills(() => turnOffSkill(id, off)))}
          />
        </FlpTabPanel>
      </FlpTabs>
    </main>
  );
}
