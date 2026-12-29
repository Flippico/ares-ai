import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { useEffect } from 'react';

import type { Session } from '../api';
import { inWords, namesOf } from '../apps';
import type { Nav } from '../nav';
import { keyOf, projectOf, stateTitles, titleOf } from '../sessions';
import { visible } from '../skills';
import type { Ares } from '../useAres';
import { useSessions } from '../useSessions';
import { shortTime } from '../when';
import { isMoving, rateText, useSessionRate } from '../traffic';
import { AppLogo } from './AppLogo';
import { LiveTraffic } from './LiveTraffic';
import { DetailPane, ListPane } from './Pane';
import { LoadProblem } from './PolicyProblem';
import { Row } from './Rows';
import { SessionDetail } from './SessionDetail';

// The speed of a session, or the time when it has none.
function RowEnd({ session }: { session: Session }) {
  const rate = useSessionRate(session);
  if (!rate || !isMoving(rate)) {
    return <time dateTime={new Date(session.last).toISOString()}>{shortTime(session.last)}</time>;
  }
  const isSending = rate.sent >= rate.received;
  return (
    <span className="row-rate">
      {isSending ? '↑' : '↓'} {rateText(isSending ? rate.sent : rate.received)}
    </span>
  );
}

const states: Session['state'][] = ['working', 'waiting', 'open', 'recent'];

interface Props {
  ares: Ares;
  nav: Nav;
  isNarrow: boolean;
  backLabel?: string;
}

export function SessionsPage({ ares, nav, isNarrow, backLabel }: Props) {
  const { place, open, select } = nav;
  const { data, refresh } = useSessions();
  const { value, error } = data;
  const sessions = value?.sessions ?? [];
  const nameOf = namesOf(ares.apps.value);
  const chosen = sessions.find((session) => keyOf(session) === place.item);
  // An item that has left the list gives way to the first one.
  const current = chosen ?? (isNarrow ? undefined : sessions[0]);
  const toPick = !isNarrow && !chosen && sessions[0] ? keyOf(sessions[0]) : undefined;
  // Keeps the session in view while the list sorts itself anew.
  useEffect(() => {
    if (toPick !== undefined) select(toPick, true);
  }, [toPick, select]);

  const detail = current && (
    <DetailPane key={keyOf(current)} label={titleOf(current, nameOf(current.app))}>
      <SessionDetail session={current} app={nameOf(current.app)} ares={ares} nav={nav} />
    </DetailPane>
  );
  if (isNarrow && detail && !place.isPicked) return detail;

  const problem = error !== undefined && (
    <LoadProblem title="Can’t load the sessions" error={error} onRetry={refresh} />
  );
  const live = <LiveTraffic nameOf={nameOf} />;
  const panes = (
    <>
      <ListPane nav={nav} title="Sessions" isNarrow={isNarrow} backLabel={backLabel}>
        {isNarrow && live}
        {!value && error === undefined && <FlpSkeleton size="s" lines={5} className="list-note" />}
        {isNarrow && problem && <div className="list-note">{problem}</div>}
        {states.map((state) => {
          const own = sessions.filter((session) => session.state === state);
          if (own.length === 0) return null;
          return (
            <div key={state}>
              <h2 className="list-label">
                {stateTitles[state]} <span className="list-count">{own.length}</span>
              </h2>
              <ul className="rows" role="list" aria-label={stateTitles[state]}>
                {own.map((session) => {
                  const key = keyOf(session);
                  const app = nameOf(session.app);
                  const project = visible(projectOf(session));
                  return (
                    <Row
                      key={key}
                      id={key}
                      isSelected={!isNarrow && session === current}
                      onOpen={(id) => (isNarrow ? open({ page: 'sessions', item: id }) : select(id))}
                      icon={
                        <span className="row-sign" data-state={state}>
                          <AppLogo id={session.app} size={18} />
                        </span>
                      }
                      title={titleOf(session, app)}
                      detail={[app, project].filter(Boolean).join(', ')}
                      end={<RowEnd session={session} />}
                    />
                  );
                })}
              </ul>
            </div>
          );
        })}
        {value && sessions.length === 0 && (
          <p className="muted list-note">No AI tool was used in the last 24 hours.</p>
        )}
        {value && value.unread.length > 0 && (
          <p className="muted small list-note">
            Ares AI can’t show sessions of {inWords(value.unread.map((app) => nameOf(app)))} yet.
          </p>
        )}
      </ListPane>
      {!isNarrow &&
        (detail ?? <DetailPane label="Details">{problem || (value && <p className="muted">No session.</p>)}</DetailPane>)}
    </>
  );
  if (isNarrow) return panes;
  return (
    <div className="activity">
      {live}
      <div className="activity-panes">{panes}</div>
    </div>
  );
}
