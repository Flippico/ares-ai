import { FlpAlert } from '@flippico/design-system/alert';
import { useLayoutEffect, useMemo, useRef } from 'react';
import type { ReactNode } from 'react';

import { activityOf } from './activity';
import { ActivityPage } from './components/ActivityPage';
import { CheckText } from './components/CheckText';
import { Overview } from './components/Overview';
import { BackButton } from './components/Pane';
import { RulesPage } from './components/RulesPage';
import { SettingsPage } from './components/SettingsPage';
import { Sidebar } from './components/Sidebar';
import { SkillCheck } from './components/SkillCheck';
import { Toolbar } from './components/Toolbar';
import { focusHeading, pageTitles, useNarrow, useNav } from './nav';
import type { Place } from './nav';
import { overviewRows } from './overview';
import { isActive } from './protection';
import { needsLook } from './skills';
import { useAres } from './useAres';

export function App() {
  const ares = useAres();
  const isNarrow = useNarrow();
  const nav = useNav(isNarrow);
  const main = useRef<HTMLElement>(null);
  const wasInside = useRef(false);
  const { place, previous } = nav;

  const status = ares.status.value;
  const alerts = ares.alerts.value;
  const policy = ares.policy.value;
  const skills = ares.skills.value;
  const isChecking = isActive(status) && skills?.enabled === true;
  const { needs, history } = useMemo(
    () => activityOf(alerts ?? [], skills, isChecking),
    [alerts, skills, isChecking],
  );

  // Until everything is known, it can't be said that nothing needs the user.
  const isFirstScan = ares.scanning && skills?.skills.length === 0;
  const isKnown = Boolean(status && alerts && policy && skills) && !isFirstScan;
  const isLoading =
    isFirstScan ||
    [ares.status, ares.alerts, ares.policy, ares.skills].some(
      ({ value, error }) => value === undefined && error === undefined,
    );
  const isQuiet = isKnown && needs.length === 0;
  const isChosen = place.item !== undefined && !place.isPicked;
  const isOverview = isQuiet && place.page === 'activity' && !place.history && !isChosen;
  const rows = useMemo(
    () => (status && policy && skills && alerts ? overviewRows({ status, policy, skills, alerts }) : undefined),
    [status, policy, skills, alerts],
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
  const screen = `${place.page} ${isOverview} ${isNarrow}`;
  useLayoutEffect(() => {
    if (wasInside.current && document.activeElement === document.body) focusHeading();
  }, [screen]);

  const pageOf = (): ReactNode => {
    const list = { ares, nav, isNarrow, backLabel };
    switch (place.page) {
      case 'activity':
        return isOverview && rows ? (
          <Overview ares={ares} nav={nav} isNarrow={isNarrow} {...rows} />
        ) : (
          <ActivityPage {...list} needs={needs} history={history} isLoading={isLoading} />
        );
      case 'skill-rules':
        return <RulesPage key="skill-rules" {...list} group="skills" />;
      case 'commands':
      case 'files':
      case 'services':
      case 'tools':
        return <RulesPage key={place.page} {...list} group={place.page} />;
      default:
        return (
          <section className="pane page-pane" key={place.page} aria-label={pageTitles[place.page]}>
            {!isNarrow && (
              <header className="page-head" data-tauri-drag-region>
                {backLabel && <BackButton label={backLabel} onClick={nav.back} />}
              </header>
            )}
            <div className="view">
              {place.page === 'skills' ? (
                <SkillCheck
                  key={place.item ?? ''}
                  skills={ares.skills}
                  status={ares.status}
                  scanning={ares.scanning}
                  initial={place.item}
                  onRules={() => nav.open({ page: 'skill-rules' })}
                  onShow={ares.showSkills}
                  onRetry={ares.retrySkills}
                  onReset={ares.reset}
                  onScan={() => void ares.scan()}
                  onEnabled={ares.setSkillChecks}
                  onMode={ares.setSkillMode}
                  onApprove={ares.approve}
                  onTurnOff={ares.turnOffSkill}
                />
              ) : (
                <>
                  <h1 data-heading="page" tabIndex={-1}>
                    {pageTitles[place.page]}
                  </h1>
                  {place.page === 'check' ? (
                    <CheckText />
                  ) : (
                    <SettingsPage ares={ares} nav={nav} isNarrow={isNarrow} />
                  )}
                </>
              )}
            </div>
          </section>
        );
    }
  };

  const counts = { needs: needs.length, reviews: skills?.skills.filter(needsLook).length };
  return (
    <div
      className="app"
      data-narrow={isNarrow}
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
    </div>
  );
}
