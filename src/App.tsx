import { FlpAlert } from '@flippico/design-system/alert';
import { useLayoutEffect, useMemo, useRef } from 'react';
import type { ReactNode } from 'react';

import { activityOf } from './activity';
import { AppsPage } from './components/AppsPage';
import { ActivityPage } from './components/ActivityPage';
import { CheckText } from './components/CheckText';
import { Overview } from './components/Overview';
import { Damaged } from './components/Damaged';
import { FirstStart } from './components/FirstStart';
import { PagePane } from './components/Pane';
import { RulesPage } from './components/RulesPage';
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

export function App() {
  const ares = useAres();
  const isNarrow = useNarrow();
  const nav = useNav(isNarrow);
  const first = useFirstStart(ares);
  const main = useRef<HTMLElement>(null);
  const wasInside = useRef(false);
  const { place, previous } = nav;

  const status = ares.status.value;
  const alerts = ares.alerts.value;
  const policy = ares.policy.value;
  const skills = ares.skills.value;
  const apps = ares.apps.value;
  const { needs, history } = useMemo(
    () => activityOf(alerts ?? [], skills, apps),
    [alerts, skills, apps],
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
        ? overviewRows({ status, policy, skills, alerts, apps })
        : undefined),
    [status, policy, skills, alerts, apps],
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
  const screen = `${place.page} ${isOverview} ${isNarrow} ${isDamaged(ares.status.error)}`;
  useLayoutEffect(() => {
    if (wasInside.current && document.activeElement === document.body) focusHeading();
  }, [screen]);

  const pageOf = (): ReactNode => {
    const list = { ares, nav, isNarrow, backLabel };
    const page = { label: pageTitles[place.page], isNarrow, backLabel, onBack: nav.back };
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
          <ActivityPage {...list} needs={needs} history={history} isLoading={isLoading} />
        );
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
      data-first={first.step !== undefined || first.isDeciding}
      onClickCapture={({ target }) => {
        // WebKit doesn't focus a button that is clicked, so there would be no place to return to.
        const button = target instanceof Element && target.closest<HTMLElement>('button[data-key]');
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
      {first.step ? (
        <FirstStart
          step={first.step}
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
      ) : first.isDeciding ? null : (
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
