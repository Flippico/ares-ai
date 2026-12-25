import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpEmpty } from '@flippico/design-system/empty';
import { FlpPopconfirm } from '@flippico/design-system/popconfirm';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { useRef, useState } from 'react';

import type { Alert, Source } from '../api';
import { isUnchecked, splitPath } from '../describe';
import type { Loaded } from '../loaded';
import { Findings } from './Findings';
import { StatusGlyph } from './StatusGlyph';

const RECENT = 10;
const time = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

const outcomes = {
  warned: 'Sent with a warning',
  blocked: 'Blocked',
  masked: 'Hidden from Claude',
  exposed: 'Claude saw this',
} as const satisfies Record<Alert['action'], string>;

const sources = {
  prompt: 'Your prompt',
  file: 'File',
  command: 'Command',
  tool: 'Tool',
} as const satisfies Record<Source['kind'], string>;

function SourceLine({ source: { kind, name } }: { source: Source }) {
  const { file, folder } = kind === 'file' ? splitPath(name) : { file: name, folder: '' };
  return (
    <p className="source">
      {sources[kind]}
      {file && (
        <>
          {' '}
          <code>{file}</code>
        </>
      )}
      {folder && (
        <span className="muted">
          {' in '}
          <code>{folder}</code>
        </span>
      )}
    </p>
  );
}

function AlertRow({ alert }: { alert: Alert }) {
  const unchecked = isUnchecked(alert);
  return (
    <li>
      <div className="alert-head">
        <strong>
          {alert.action === 'exposed' && <StatusGlyph state="attention" />}
          {unchecked ? 'Not checked' : outcomes[alert.action]}
        </strong>
        <span className="project muted">{alert.project}</span>
        <time className="muted" dateTime={new Date(alert.at).toISOString()}>
          {time.format(alert.at)}
        </time>
      </div>
      <SourceLine source={alert.source} />
      {alert.action === 'exposed' && (
        <p className="alert-note">
          {unchecked
            ? 'This was too large to check, so nothing in it was hidden from Claude.'
            : 'This was not hidden. If it includes a real key or password, replace it.'}
        </p>
      )}
      {!unchecked && <Findings findings={alert.findings} />}
    </li>
  );
}

function Alerts({ alerts }: { alerts: Alert[] }) {
  const [expanded, setExpanded] = useState(false);
  const newestFirst = alerts.toSorted((a, b) => b.at - a.at);

  return (
    <>
      <ul className="alerts" role="list">
        {newestFirst.slice(0, expanded ? undefined : RECENT).map((alert) => (
          <AlertRow key={alert.id} alert={alert} />
        ))}
      </ul>
      {alerts.length > RECENT && (
        <div className="more">
          <FlpButton aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
            {expanded ? `Show the latest ${RECENT}` : `Show all ${alerts.length}`}
          </FlpButton>
        </div>
      )}
    </>
  );
}

interface Props {
  alerts: Loaded<Alert[]>;
  onRetry: () => Promise<boolean>;
  onClear: () => Promise<boolean>;
}

export function AlertList({ alerts: { value: alerts, error }, onRetry, onClear }: Props) {
  const title = useRef<HTMLHeadingElement>(null);

  // The button that was used goes away on success, so focus moves to the heading.
  const thenFocusTitle = async (action: () => Promise<boolean>) => {
    if (await action()) title.current?.focus();
  };

  return (
    <section aria-labelledby="alerts-title" aria-busy={!alerts && error === undefined}>
      <div className="section-head">
        <h2 id="alerts-title" ref={title} tabIndex={-1}>
          Alerts
        </h2>
        {alerts && alerts.length > 0 && (
          <FlpPopconfirm
            size="s"
            label="Clear alerts"
            question="Clear all alerts?"
            confirm="Clear"
            onFlpAction={(event) => {
              if (event.detail.confirmed === true) void thenFocusTitle(onClear);
            }}
          />
        )}
      </div>
      <FlpCard>
        {error !== undefined ? (
          <FlpEmpty layout="compact" size="s" heading="Can’t load alerts" description={error}>
            <FlpButton onClick={() => void thenFocusTitle(onRetry)}>Try again</FlpButton>
          </FlpEmpty>
        ) : !alerts ? (
          <FlpSkeleton size="s" lines={3} />
        ) : alerts.length === 0 ? (
          <FlpEmpty
            layout="compact"
            size="s"
            heading="No alerts yet"
            description="Keys, passwords and personal data that Ares AI finds will show up here."
          />
        ) : (
          <Alerts alerts={alerts} />
        )}
      </FlpCard>
    </section>
  );
}
