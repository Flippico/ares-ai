import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpEmpty } from '@flippico/design-system/empty';
import { FlpPopconfirm } from '@flippico/design-system/popconfirm';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { useRef, useState } from 'react';

import type { Alert } from '../api';
import type { Loaded } from '../loaded';
import { Findings } from './Findings';

const RECENT = 10;
const time = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

function Alerts({ alerts }: { alerts: Alert[] }) {
  const [expanded, setExpanded] = useState(false);
  const newestFirst = alerts.toSorted((a, b) => b.at - a.at);

  return (
    <>
      <ul className="alerts" role="list">
        {newestFirst.slice(0, expanded ? undefined : RECENT).map((alert) => (
          <li key={alert.id}>
            <div className="alert-head">
              <strong>{alert.action === 'blocked' ? 'Blocked' : 'Sent with a warning'}</strong>
              <span className="project muted">{alert.project}</span>
              <time className="muted" dateTime={new Date(alert.at).toISOString()}>
                {time.format(alert.at)}
              </time>
            </div>
            <Findings findings={alert.findings} />
          </li>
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
            description="Prompts with keys, passwords or personal data will show up here."
          />
        ) : (
          <Alerts alerts={alerts} />
        )}
      </FlpCard>
    </section>
  );
}
