import { FlpButton } from '@flippico/design-system/button';

import { leftOutOf } from '../account';
import { inWords, isOff, isWorking, trustedNote } from '../apps';
import { thenFocusHeading } from '../nav';
import type { Nav } from '../nav';
import type { OverviewRow } from '../overview';
import type { Ares } from '../useAres';
import { Icon, Mark } from './Icon';
import { LicenseActions } from './LicenseActions';

interface Props {
  ares: Ares;
  nav: Nav;
  isNarrow: boolean;
  sees: OverviewRow[];
  uses: OverviewRow[];
}

function Line({ row, nav, isNarrow }: { row: OverviewRow; nav: Nav; isNarrow: boolean }) {
  const { id, title, opens, icon, last, lastDetail, lastOpens } = row;
  const happened = (
    <span className="grow">
      <span className="line-last">{last}</span>
      {lastDetail && <span className="row-detail">{lastDetail}</span>}
    </span>
  );
  return (
    <li className="line-row">
      <button
        type="button"
        className="line-rule"
        data-key={`rule:${id}`}
        onClick={() => nav.open(opens)}
      >
        <span className="grow">
          <span className="row-title">{title}</span>
          <span className="row-detail">{isNarrow ? row.shortRule : row.rule}</span>
        </span>
        <Icon name="chevron" />
      </button>
      <span className="line-stop">
        <Icon name={icon} />
      </span>
      {lastOpens ? (
        <button
          type="button"
          className="line-event"
          data-key={`last:${id}`}
          onClick={() => nav.open(lastOpens)}
        >
          {happened}
          <Icon name="chevron" />
        </button>
      ) : (
        <div className="line-event">{happened}</div>
      )}
    </li>
  );
}

const PLAN_LIMIT = 'Your plan doesn’t include every check.';

// What is checked right now, in which apps.
function whatIsChecked({ apps: { value: apps = [] }, status, account }: Ares, isNarrow: boolean) {
  const limit = leftOutOf(account.value).length > 0 ? PLAN_LIMIT : '';
  const off = apps.filter(isOff).map(({ name }) => name);
  if (off.length > 0) {
    const on = apps.filter(isWorking).map(({ name }) => name);
    return `Ares AI checks ${inWords(on)}. Nothing is checked in ${inWords(off)}. ${limit}`.trim();
  }
  if (limit) return limit;
  if (!status.value?.masking) return 'Your prompts are checked. Files and command output are not.';
  return isNarrow
    ? 'Ares AI checks what your AI tools see and use.'
    : 'Ares AI checks what passes between this Mac and your AI tools.';
}

export function Overview({ ares, nav, isNarrow, sees, uses }: Props) {
  const view = ares.protection;
  const isProtected = view.state === 'protected';
  const checked = whatIsChecked(ares, isNarrow);
  const section = (title: string, rows: OverviewRow[]) => (
    <>
      <h2 className="line-heading">{title}</h2>
      <ul role="list" aria-label={title}>
        {rows.map((row) => (
          <Line key={row.id} row={row} nav={nav} isNarrow={isNarrow} />
        ))}
      </ul>
    </>
  );

  const isStacked = Boolean(view.isChoice || view.isLocked);
  const history = (
    <FlpButton
      variant={isStacked ? 'ghost' : 'default'}
      data-key="history"
      onClick={() => nav.open({ page: 'activity', history: true })}
    >
      History
    </FlpButton>
  );

  return (
    <section className="overview" data-protected={isProtected}>
      <div className="pane overview-body">
        <div className="drag-strip" data-tauri-drag-region />
        <header className="overview-head" data-choice={isStacked}>
          <div className="grow">
            <h1 data-heading="page" tabIndex={-1}>
              {isProtected ? 'Nothing needs you' : view.title}
            </h1>
            <p className="muted">
              {isProtected
                ? `${checked} ${trustedNote(ares.apps.value, checked === PLAN_LIMIT)}`.trim()
                : view.text}
            </p>
            {!isProtected && view.note && <p className="muted">{view.note}</p>}
          </div>
          {view.isLocked ? (
            <div className="overview-actions">
              <LicenseActions ares={ares} nav={nav} />
              {history}
            </div>
          ) : view.isChoice ? (
            <div className="overview-actions">
              <FlpButton
                variant="primary"
                data-key="choose"
                onClick={() => nav.open({ page: 'apps' })}
              >
                {view.action}
              </FlpButton>
              {history}
            </div>
          ) : (
            <>
              {history}
              {view.action && (
                <FlpButton variant="primary" onClick={() => thenFocusHeading(ares.protectAll(true))}>
                  {view.action}
                </FlpButton>
              )}
            </>
          )}
        </header>
        <div className="line">
          <div className="line-row line-columns">
            <span>Your rules</span>
            <span className="line-stop">
              <Mark />
            </span>
            <span className="line-event">{isProtected ? 'What last happened' : 'Right now'}</span>
          </div>
          {section('What AI gets to see', sees)}
          {section('What AI may use', uses)}
        </div>
      </div>
      <footer className="line-row line-end">
        <strong>Not checked</strong>
        <span className="line-stop">
          <Icon name="none" />
        </span>
        <span className="line-event">
          {isNarrow
            ? 'Images, @ files, files like CLAUDE.md'
            : 'Images, files you attach with @, and instruction files such as CLAUDE.md'}
        </span>
      </footer>
    </section>
  );
}
