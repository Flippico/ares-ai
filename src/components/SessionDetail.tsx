import { FlpAlert } from '@flippico/design-system/alert';
import { FlpButton } from '@flippico/design-system/button';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { FlpStatusDot } from '@flippico/design-system/status-dot';
import { useState } from 'react';

import { alertKey } from '../activity';
import type { SentItem, Session } from '../api';
import { shortPath } from '../describe';
import type { Nav } from '../nav';
import { groupOf, sizeText, stateTexts, titleOf } from '../sessions';
import type { Group } from '../sessions';
import { count, formatNumber, visible } from '../skills';
import { isMoving, rateText, useSessionRate } from '../traffic';
import type { Ares } from '../useAres';
import { useSent } from '../useSessions';
import { longTimeInText } from '../when';
import { AppLogo } from './AppLogo';
import { Icon, Mark } from './Icon';
import { SentList } from './SentList';

const dots: Partial<Record<Session['state'], 'success' | 'warning'>> = { working: 'success', waiting: 'warning' };
const groups: Group[] = ['prompts', 'files', 'commands', 'tools', 'added'];

// From this Mac to the provider. The dots move only while something is sent.
function Flow({ session, app }: { session: Session; app: string }) {
  const { provider, model, tokens, state } = session;
  const rate = useSessionRate(session);
  // Only Claude Code says which connection belongs to which session.
  const isLive = session.app === 'claude' ? isMoving(rate) : state === 'working';
  return (
    <div className="flow" data-live={isLive}>
      <div className="flow-stops">
        <span className="flow-stop">
          <Mark size={22} />
        </span>
        <span className="flow-line" aria-hidden="true">
          <span />
          <span />
          <span />
        </span>
        <span className="flow-stop">
          <AppLogo id={session.app} size={22} />
        </span>
      </div>
      <div className="flow-names">
        <span>
          <strong>This Mac</strong>
          <span className="muted small">{app}</span>
        </span>
        <span>
          <strong>{visible(provider)}</strong>
          {model && <span className="muted small">{visible(model)}</span>}
        </span>
      </div>
      {rate && (
        <p className="flow-note">
          Right now: <strong>{rateText(rate.sent)}</strong> sent, <strong>{rateText(rate.received)}</strong> received.
        </p>
      )}
      {tokens !== null && (
        <p className="flow-note">
          The last request sent about <strong>{formatNumber(tokens)} tokens</strong>. {app} sends the whole
          conversation again each time.
        </p>
      )}
    </div>
  );
}

interface AmountsProps {
  items: SentItem[];
  app: string;
  picked?: Group;
  onPick: (group?: Group) => void;
}

// How much of each kind was sent. A click shows only that kind.
function Amounts({ items, app, picked, onPick }: AmountsProps) {
  const names: Record<Group, string> = {
    prompts: 'Messages',
    files: 'Files',
    commands: 'Command output',
    tools: 'Tools and services',
    added: `Added by ${app}`,
  };
  const amounts = groups
    .map((group) => {
      const own = items.filter((item) => groupOf(item) === group);
      return { group, number: own.length, bytes: own.reduce((sum, { bytes }) => sum + bytes, 0) };
    })
    .filter(({ number }) => number > 0);
  const most = Math.max(...amounts.map(({ bytes }) => bytes), 1);
  return (
    <ul className="amounts" role="list" aria-label="Kinds of data">
      {amounts.map(({ group, number, bytes }) => (
        <li key={group}>
          <button
            type="button"
            className="amount"
            aria-pressed={picked === group}
            onClick={() => onPick(picked === group ? undefined : group)}
          >
            <span className="amount-name">{names[group]}</span>
            <span className="amount-bar" aria-hidden="true">
              <span style={{ transform: `scaleX(${Math.max(bytes / most, 0.01)})` }} />
            </span>
            <span className="amount-size">
              {sizeText(bytes)}
              <span className="muted"> in {formatNumber(number)}</span>
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

interface Props {
  session: Session;
  app: string;
  ares: Ares;
  nav: Nav;
}

export function SessionDetail({ session, app, ares, nav }: Props) {
  const { data, retry } = useSent(session);
  const [picked, setPicked] = useState<Group>();
  const [onlyReplaced, setOnlyReplaced] = useState(false);
  const { value: sent, error } = data;
  const alerts = ares.alerts.value?.filter(
    (alert) => alert.app === session.app && alert.sessionId === session.sessionId,
  );
  const seen = alerts?.filter(({ action, findings }) => action === 'exposed' && findings.length > 0) ?? [];
  const latest = seen[0];
  const replaced = sent?.items.filter(({ hidden }) => hidden > 0) ?? [];
  const values = replaced.reduce((sum, { hidden }) => sum + hidden, 0);
  const isFiltered = onlyReplaced && replaced.length > 0;
  const shown =
    (isFiltered ? replaced : sent?.items)?.filter((item) => picked === undefined || groupOf(item) === picked) ?? [];

  return (
    <article className="session">
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        {titleOf(session, app)}
      </h2>
      <p className="session-state">
        <FlpStatusDot tone={dots[session.state] ?? 'idle'} label={stateTexts[session.state]} />
        <span className="muted">
          {session.folder && `${visible(shortPath(session.folder))} · `}
          last change {longTimeInText(session.last)}
        </span>
      </p>
      <Flow session={session} app={app} />
      {latest && (
        <FlpAlert open live="polite" size="s" variant="warning" className="notice session-alert">
          <Icon slot="icon" name="warning" />
          <span className="grow">
            The AI saw sensitive data {count(seen.length, 'time', 'times')} in this session.
          </span>
          <FlpButton size="s" onClick={() => nav.open({ page: 'activity', item: alertKey(latest.id) })}>
            Show
          </FlpButton>
        </FlpAlert>
      )}
      {replaced.length > 0 && (
        <FlpAlert open live="polite" size="s" className="notice session-alert">
          <Icon slot="icon" name="lock" />
          <span className="grow">
            {count(values, 'value was', 'values were')} replaced in {count(replaced.length, 'message', 'messages')}{' '}
            below.
          </span>
          <FlpButton
            size="s"
            onClick={() => {
              // A kind without replaced values would leave the list empty.
              setPicked(undefined);
              setOnlyReplaced(!isFiltered);
            }}
          >
            {isFiltered ? 'Show all' : 'Show only these'}
          </FlpButton>
        </FlpAlert>
      )}
      <h3 className="session-heading">What was sent</h3>
      {error !== undefined ? (
        <>
          <p className="muted">{error}</p>
          <FlpButton className="section-action" onClick={retry}>
            Try again
          </FlpButton>
        </>
      ) : sent === undefined ? (
        <FlpSkeleton size="s" lines={5} />
      ) : sent === null || sent.items.length === 0 ? (
        <p className="muted">Nothing yet.</p>
      ) : (
        <>
          {sent.isPart && (
            <p className="muted">
              This is a long conversation, so you see only the newest {formatNumber(sent.items.length)} entries.
            </p>
          )}
          <Amounts items={isFiltered ? replaced : sent.items} app={app} picked={picked} onPick={setPicked} />
          <SentList key={`${picked} ${isFiltered}`} items={shown}
            session={session}
            alerts={alerts ?? []}
            onOpen={(alert) => nav.open({ page: 'activity', item: alertKey(alert.id) })}
          />
          <p className="muted small session-source">
            Read from the conversation that {app} stores on this Mac. Ares AI doesn’t copy it or send it anywhere.
          </p>
        </>
      )}
    </article>
  );
}
