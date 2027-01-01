import { FlpAlert } from '@flippico/design-system/alert';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';

import { gateOf, leftOutOf } from './account';
import { activityOf } from './activity';
import { onShowActivity, onShowTraffic } from './api';
import { AccountGate } from './components/AccountGate';
import { AppsPage } from './components/AppsPage';
import { ActivityPage } from './components/ActivityPage';
import { CheckText } from './components/CheckText';
import { Overview } from './components/Overview';
import { Damaged } from './components/Damaged';
import { FirstStart } from './components/FirstStart';
import { PagePane } from './components/Pane';
import { LicenseKey } from './components/LicenseKey';
import { Paywall } from './components/Paywall';
import { RulesPage } from './components/RulesPage';
import { SessionsPage } from './components/SessionsPage';
import { SettingsPage } from './components/SettingsPage';
import { Sidebar } from './components/Sidebar';
import { SkillsPage } from './components/SkillsPage';
import { Toolbar } from './components/Toolbar';
import { isDamaged } from './damage';
import { focusHeading, pageTitles, useNarrow, useNav } from './nav';
import type { Place } from './nav';
import { overviewRows } from './overview';
import { problemOf } from './apps';
import { needsLook } from './skills';
import { useAres } from './useAres';
import { useFirstStart } from './useFirstStart';

const SHOWN_FOR = 8000;

export function App() {
  const ares = useAres();
  const isNarrow = useNarrow();
  const nav = useNav(isNarrow);
  const first = useFirstStart(ares);
  const main = useRef<HTMLElement>(null);
  const wasInside = useRef(false);
  const { place, previous, home, go } = nav;
  // A new number starts the list anew, without a filter and with its first item.
  const [timesShown, setTimesShown] = useState(0);
  useEffect(() => {
    const listening = onShowActivity(() => {
      home();
      setTimesShown((times) => times + 1);
    }).catch(() => () => {});
    return () => void listening.then((stop) => stop());
  }, [home]);
  useEffect(() => {
    const listening = onShowTraffic(() => go('sessions')).catch(() => () => {});
    return () => void listening.then((stop) => stop());
  }, [go]);

  const { blocks } = ares;
  const status = ares.status.value;
  const alerts = ares.alerts.value;
  const policy = ares.policy.value;
  const skills = ares.skills.value;
  const apps = ares.apps.value;
  const { value: account, isEnteringKey, enterKeyScreen, dismissed, dismiss } = ares.account;
  const gate = gateOf(account);
  const isDeciding = first.isDeciding || (!account && ares.account.error === undefined);
  // Without a license the first start would promise a protection that doesn't run.
  const step = account?.mayRun === false ? undefined : first.step;
  const { success, dismissSuccess } = ares;
  useEffect(() => {
    if (!success) return undefined;
    const later = setTimeout(dismissSuccess, SHOWN_FOR);
    return () => clearTimeout(later);
  }, [success]);
  const { needs, history } = useMemo(
    () => activityOf(alerts ?? [], skills, apps, account),
    [alerts, skills, apps, account],
  );

  // Until everything is known, it can't be said that nothing needs the user.
  const isFirstScan = ares.scanning && skills?.skills.length === 0;
  const isKnown = Boolean(status && apps && alerts && policy && skills) && !isFirstScan;
  const isLoading =
    isFirstScan ||
    [ares.status, ares.apps, ares.alerts, ares.policy, ares.skills].some(
      ({ value, error }) => value === undefined && error === undefined,
    );
  const isQuiet = isKnown && needs.length === 0;
  const isChosen = place.item !== undefined && !place.isPicked;
  const isOverview = isQuiet && place.page === 'activity' && !place.history && !isChosen;
  const rows = useMemo(
    () => (status && policy && skills && alerts && apps
        ? overviewRows({ status: { ...status, blocking: blocks }, policy, skills, alerts, apps, leftOut: leftOutOf(account) })
        : undefined),
    [status, blocks, policy, skills, alerts, apps, account],
  );

  const titleOf = ({ page, history: isHistory }: Place) => {
    if (page !== 'activity') return pageTitles[page];
    if (isHistory) return 'History';
    return isQuiet ? 'Overview' : 'Activity';
  };
  // With something to do, the list and History are the same screen.
  const isSameScreen = !isNarrow && place.page === 'activity' && previous?.page === 'activity' && !isQuiet;
  const backLabel = previous && !isSameScreen ? titleOf(previous) : undefined;

  // The screen can change by itself, for example when an alert arrives. Focus must not get lost then.
  const screen = `${place.page} ${isOverview} ${isNarrow} ${isDamaged(ares.status.error)} ${account?.connectBefore}`;
  useLayoutEffect(() => {
    if (wasInside.current && document.activeElement === document.body) focusHeading();
  }, [screen]);

  // A screen of its own has nothing to give focus back to.
  const cover = isEnteringKey ? 'key' : (gate ?? step);
  const lastCover = useRef(cover);
  useEffect(() => {
    const wasCovered = lastCover.current !== undefined;
    lastCover.current = cover;
    if (wasCovered && !cover) focusHeading();
  }, [cover]);

  const paywall = account?.settings.paywall;
  const isOffered =
    (paywall === 'on-start-dismissible' && !dismissed.includes('start')) || paywall === 'on-start-required';
  const isWithoutLicense = account?.decision === 'no-license' || account?.decision === 'ended';
  const showsPlans = place.item === 'plans' && account !== undefined;
  const showsOffer =
    showsPlans ||
    (isOffered && isWithoutLicense && account.settings.plans.length > 0 && !place.history && !isChosen);

  const pageOf = (): ReactNode => {
    const list = { ares, nav, isNarrow, backLabel };
    const page = { label: pageTitles[place.page], isNarrow, backLabel, onBack: nav.back };
    if (place.page === 'activity' && showsOffer) {
      const close = () => {
        if (showsPlans) nav.home();
        else dismiss('start');
        setTimeout(focusHeading);
      };
      return (
        <PagePane {...page} label="Plans">
          <Paywall
            ares={ares}
            title="Choose a plan"
            text="Ares AI needs a license to check your AI tools. Nothing is checked right now."
            onClose={showsPlans || paywall === 'on-start-dismissible' ? close : undefined}
          />
        </PagePane>
      );
    }
    const { error } = ares.status;
    if (isDamaged(error) && (place.page === 'activity' || place.page === 'settings')) {
      return (
        <PagePane {...page}>
          <Damaged ares={ares} error={error} what="settings" isPage />
        </PagePane>
      );
    }
    switch (place.page) {
      case 'activity':
        return isOverview && rows ? (
          <Overview ares={ares} nav={nav} isNarrow={isNarrow} {...rows} />
        ) : (
          <ActivityPage key={timesShown} {...list} needs={needs} history={history} isLoading={isLoading} />
        );
      case 'sessions':
        return <SessionsPage {...list} />;
      case 'apps':
        return <AppsPage {...list} />;
      case 'skills':
        return <SkillsPage {...list} />;
      case 'settings':
        return <SettingsPage {...list} />;
      case 'check':
        return (
          <PagePane {...page}>
            <CheckText isNarrow={isNarrow} />
          </PagePane>
        );
      default:
        return <RulesPage key={place.page} {...list} group={place.page} />;
    }
  };

  const counts = {
    needs: needs.length,
    reviews: skills?.skills.filter(needsLook).length,
    troubled: apps?.filter(problemOf).length,
  };
  return (
    <div
      className="app"
      data-narrow={isNarrow}
      data-first={isEnteringKey || gate !== undefined || step !== undefined || isDeciding}
      onClickCapture={({ target }) => {
        // WebKit doesn't focus a button that is clicked, so there would be no place to return to.
        const button = target instanceof Element && target.closest<HTMLElement>(':is(button, flp-button, flp-icon-button)[data-key]');
        if (button) button.focus({ preventScroll: true });
      }}
    >
      <p className="sr-only" role="status">
        {ares.news.text && <span key={ares.news.id}>{ares.news.text}</span>}
      </p>
      {ares.failure && (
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
              ares.dismissFailure();
              main.current?.focus({ preventScroll: true });
            }}
          >
            {ares.failure}
          </FlpAlert>
        </div>
      )}
      {!ares.failure && success && (
        <div className="failure">
          <FlpAlert open size="s" variant="success" heading={success} />
        </div>
      )}
      {isEnteringKey ? (
        <LicenseKey
          ares={ares}
          onBack={() => enterKeyScreen(false)}
          onDone={() => {
            enterKeyScreen(false);
            nav.home();
          }}
        />
      ) : gate ? (
        <AccountGate gate={gate} ares={ares} />
      ) : step ? (
        <FirstStart
          step={step}
          ares={ares}
          onChoose={first.choose}
          onNext={first.next}
          onLook={() => {
            first.finish();
            nav.go('skills');
            setTimeout(focusHeading);
          }}
          onDone={() => {
            first.finish();
            nav.home();
          }}
        />
      ) : isDeciding ? null : (
        <>
          {isNarrow ? (
            <Toolbar ares={ares} nav={nav} backLabel={previous ? titleOf(previous) : ''} isOverview={isOverview} {...counts} />
          ) : (
            <Sidebar ares={ares} nav={nav} {...counts} />
          )}
          <main
            className="content"
            ref={main}
            tabIndex={-1}
            onFocusCapture={() => {
              wasInside.current = true;
            }}
            onBlurCapture={(event) => {
              if (event.relatedTarget && !event.currentTarget.contains(event.relatedTarget)) {
                wasInside.current = false;
              }
            }}
          >
            {pageOf()}
          </main>
        </>
      )}
    </div>
  );
}
