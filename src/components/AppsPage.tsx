import { FlpButton } from '@flippico/design-system/button';

import { abilities, uncovered } from '../abilities';
import { hasAccount, isLeftOut } from '../account';
import type { Ability, Account, App } from '../api';
import {
  isOnlyInTrusted,
  isTooOld,
  managedText,
  problemOf,
  problemText,
  productText,
  updateText,
} from '../apps';
import { thenFocusHeading } from '../nav';
import type { Nav } from '../nav';
import type { Ares } from '../useAres';
import { longTimeInText } from '../when';
import { AppProblem } from './AppProblem';
import { Icon } from './Icon';
import { DetailPane, ListPane } from './Pane';
import { LoadProblem } from './PolicyProblem';
import { Row } from './Rows';
import { DetailLoading, ListLoading } from './RulesLoading';
import { Switch } from './Switch';

const answers = {
  yes: { label: 'Works', icon: 'tick' },
  partly: { label: 'Partly', icon: 'info' },
  no: { label: 'Not possible', icon: 'none' },
} as const satisfies Record<Ability, { label: string; icon: string }>;

const NOT_IN_PLAN = { label: 'Not in your plan', icon: 'none' } as const;

function Uncovered({ name, limits, products }: App) {
  const isMeant = (code: string) =>
    limits.includes(code) && (code !== 'not-in-local-harness' || products.includes('vscode'));
  const places = Object.keys(uncovered).filter(isMeant).map((code) => uncovered[code]);
  if (places.length === 0) return null;
  return (
    <div className="quiet-box uncovered">
      <strong>Where {name} isn’t protected</strong>
      <ul className="muted">
        {places.map((place) => (
          <li key={place}>{place}</li>
        ))}
      </ul>
    </div>
  );
}

function WhatWorks({ id: app, name, can, leftOut, limits, account }: App & { account?: Account }) {
  const isScanned = !isLeftOut(account, 'skill_scanner');
  return (
    <section className="detail-section">
      <h3>What works in {name}</h3>
      <ul className="found-rows abilities" role="list">
        {abilities.map(({ id, title, no, yes, partly }) => {
          const answer = can[id];
          const note =
            answer === 'yes'
              ? yes?.[app]
              : answer === 'partly'
                ? (partly?.[app] ?? 'Not in every case.')
                : no(name, isScanned);
          const isMissing = leftOut?.includes(id) ?? false;
          const { label, icon } = isMissing ? NOT_IN_PLAN : answers[answer];
          return (
            <li key={id} data-answer={answer}>
              <Icon name={icon} />
              <div className="grow">
                {title}
                {note && !isMissing && <p className="muted small">{note}</p>}
              </div>
              <span className="row-choice">{label}</span>
            </li>
          );
        })}
        {hasAccount(account) && limits.includes('stops-silently-without-license') && (
          <li data-answer="no">
            <Icon name="none" />
            <div className="grow">
              Tells you when Ares AI is off
              <p className="muted small">If your license ends, only Ares AI tells you, not {name}.</p>
            </div>
            <span className="row-choice">Not possible</span>
          </li>
        )}
      </ul>
    </section>
  );
}

const isLimited = ({ can, leftOut = [] }: App) => can.hideOutput !== 'yes' || leftOut.length > 0;

function Detail({ app, ares }: { app: App; ares: Ares }) {
  const { id, name, found } = app;
  const problem = problemOf(app);
  if (problem) return <AppProblem app={app} problem={problem} ares={ares} />;
  const title = (
    <h2 className="detail-title grow" data-heading="item" tabIndex={-1}>
      {name}
    </h2>
  );
  if (!found) {
    return (
      <article>
        {title}
        <p className="muted lead">
          Ares AI didn’t find {name} on this Mac. Install it and run it once. Then you can protect it
          here.
        </p>
        <FlpButton className="find-action" onClick={() => thenFocusHeading(ares.checkApp(app))}>
          Check again
        </FlpButton>
      </article>
    );
  }
  const { isPaused = false } = app;
  const isManaged = app.hooksManaged && !isPaused;
  const isOn = app.protection === 'on' && !isPaused && !isManaged;
  const isOld = !isOn && isTooOld(app);
  const productNote = productText(app);
  const used = app.lastUsed === null ? '' : ` Used ${longTimeInText(app.lastUsed)}.`;
  const lead = isOnlyInTrusted(app)
    ? `Protected. Only in folders that you trust in ${name}.`
    : `${isLimited(app) ? 'Protected, with limits' : 'Protected'}.${used}`;
  return (
    <article className="rule-detail">
      <div className="title-row">
        {title}
        {!isOld && !isManaged && !isPaused && (
          <Switch
            label={`Protect ${name}`}
            checked={isOn}
            onChange={(on) => ares.protect([id], on)}
          />
        )}
      </div>
      <p className="muted lead">
        {isOn
          ? lead
          : `${isManaged ? 'Not allowed by your company' : 'Off'}. Nothing is checked in ${name}.`}
      </p>
      {productNote && <p className="muted found-on">{productNote}</p>}
      {isOn ? (
        <>
          <WhatWorks {...app} account={ares.account.value} />
          <Uncovered {...app} />
        </>
      ) : (
        <p className="muted kept-note">
          {isPaused
            ? 'Protection is off for all AI tools because of your license. Your rules and approvals are kept.'
            : isManaged
              ? managedText(app)
              : isOld
                ? `${updateText(app)} Update it to protect it here.`
                : 'Your rules and approvals are kept. They count again when you turn it on.'}
        </p>
      )}
      {isManaged && (
        <div className="skill-actions">
          <FlpButton onClick={() => thenFocusHeading(ares.checkApp(app))}>Check again</FlpButton>
          <FlpButton onClick={() => void ares.showAppSettings(id)}>Show the company’s file</FlpButton>
        </div>
      )}
    </article>
  );
}

function stateOf(app: App) {
  const problem = problemOf(app);
  if (problem) return { icon: 'warning', text: problemText(app, problem).short } as const;
  if (!app.found) return { icon: 'none', text: 'Not found on this Mac' } as const;
  const limited = isOnlyInTrusted(app)
    ? 'Protected in trusted folders'
    : isLimited(app)
      ? 'Protected, with limits'
      : 'Protected';
  if (app.hooksManaged && !app.isPaused) return { icon: 'off', text: 'Not allowed by your company' } as const;
  return app.protection === 'on' && !app.isPaused
    ? ({ icon: 'check', text: limited } as const)
    : ({ icon: 'off', text: 'Off' } as const);
}

interface Props {
  ares: Ares;
  nav: Nav;
  isNarrow: boolean;
  backLabel?: string;
}

export function AppsPage({ ares, nav, isNarrow, backLabel }: Props) {
  const { place, open, select } = nav;
  const { value: apps, error } = ares.apps;
  const found = apps?.filter((app) => app.found) ?? [];
  const missing = apps?.filter((app) => !app.found) ?? [];
  const chosen = apps?.find(({ id }) => id === place.item);
  // The first one that needs the user, if there is one.
  const app = chosen ?? (isNarrow ? undefined : (found.find(problemOf) ?? found[0] ?? missing[0]));

  const detail = app && (
    <DetailPane key={app.id} label={app.name}>
      <Detail app={app} ares={ares} />
    </DetailPane>
  );
  if (isNarrow && detail && !place.isPicked) return detail;

  const isLoading = !apps && error === undefined;
  const problem = !apps && error !== undefined && (
    <LoadProblem title="Can’t load your AI tools" error={error} onRetry={ares.retryApps} />
  );
  const group = (title: string, shown: App[]) =>
    shown.length > 0 && (
      <>
        <h2 className="list-label">{title}</h2>
        <ul className="rows" role="list" aria-label={title}>
          {shown.map((each) => {
            const { icon, text } = stateOf(each);
            return (
              <Row
                key={each.id}
                id={each.id}
                isSelected={!isNarrow && each.id === app?.id}
                onOpen={(item) =>
                  isNarrow ? open({ ...place, item, isPicked: false }) : select(item)
                }
                icon={<Icon name={icon} />}
                title={each.name}
                detail={text}
              />
            );
          })}
        </ul>
      </>
    );

  return (
    <>
      <ListPane
        nav={nav}
        title="AI tools"
        isNarrow={isNarrow}
        hasTitle
        backLabel={backLabel}
        action={
          <button
            type="button"
            className="icon-button"
            aria-label="Check again"
            title="Check again"
            data-key="check-apps"
            onClick={() => {
              void ares.retryApps().then((loaded) => loaded && ares.announce('AI tools checked.'));
            }}
          >
            <Icon name="refresh" />
          </button>
        }
      >
        {isLoading && <ListLoading label="Looking for your AI tools" />}
        {isNarrow && problem && <div className="list-note">{problem}</div>}
        {group('Found on this Mac', found)}
        {group('Not installed', missing)}
      </ListPane>
      {!isNarrow &&
        (detail ?? (
          <DetailPane label="AI tools">{isLoading ? <DetailLoading /> : problem}</DetailPane>
        ))}
    </>
  );
}
