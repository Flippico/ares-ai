import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpEmpty } from '@flippico/design-system/empty';
import { FlpPopconfirm } from '@flippico/design-system/popconfirm';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import type { Alert, Source } from '../api';
import { isUnchecked, readable, splitPath, splitTool, time } from '../describe';
import type { Loaded } from '../loaded';
import { fade, makeRoom, ms, wait } from '../motion';
import { skillReasonText } from '../rules';
import { Findings } from './Findings';
import { StatusGlyph } from './StatusGlyph';

const RECENT = 10;

const outcomes = {
  warned: 'Sent with a warning',
  blocked: 'Blocked',
  masked: 'Hidden from Claude',
  exposed: 'Claude saw this',
  denied: 'Blocked by your choice',
  'skill-blocked': 'Skill blocked',
  'skill-warned': 'Warning about a skill',
} as const satisfies Record<Alert['action'], string>;

const sources = {
  prompt: 'Your prompt',
  file: 'File',
  command: 'Command',
  tool: 'Tool',
  skill: 'Skill',
} as const satisfies Record<Source['kind'], string>;

function SourceLine({ source: { kind, name } }: { source: Source }) {
  const connected = kind === 'tool' ? splitTool(name) : undefined;
  if (connected) {
    return (
      <p className="source">
        Tool {readable(connected.tool)}
        <span className="muted"> from {readable(connected.service)}</span>
      </p>
    );
  }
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
    <li data-id={alert.id} data-action={alert.action}>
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
      {alert.skillReason && <p className="alert-note">{skillReasonText(alert.skillReason)}</p>}
      {alert.findings.length > 0 && <Findings findings={alert.findings} />}
    </li>
  );
}

interface Props {
  alerts: Loaded<Alert[]>;
  onRetry: () => Promise<boolean>;
  // Calls `leave` once the alerts are cleared, and waits for it before it empties the list.
  onClear: (leave: () => Promise<void>) => Promise<boolean>;
}

export function AlertList({ alerts: { value: alerts, error }, onRetry, onClear }: Props) {
  const [expanded, setExpanded] = useState(false);
  const title = useRef<HTMLHeadingElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const frameHeight = useRef(0);
  const known = useRef<Set<string>>(undefined);
  const entering = useRef<Animation[]>([]);
  const leaving = useRef<Animation>(undefined);

  useEffect(() => {
    if (!frame.current) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) frameHeight.current = entry.contentRect.height;
    });
    observer.observe(frame.current);
    return () => observer.disconnect();
  }, []);

  useLayoutEffect(() => {
    leaving.current?.cancel();
    if (!alerts) return;
    const before = known.current;
    known.current = new Set(alerts.map(({ id }) => id));
    if (!before || !frame.current || !list.current) return;
    const rows = [...list.current.children] as HTMLElement[];
    const added = rows.filter((row) => !before.has(row.dataset.id ?? ''));
    if (added.length === 0) return;
    entering.current = makeRoom(
      frame.current,
      list.current,
      added,
      frameHeight.current,
      entering.current,
    );
  }, [alerts]);

  const clear = async () => {
    const cleared = await onClear(async () => {
      if (!content.current) return;
      leaving.current = fade(content.current, 1, 0, '--exit');
      await wait(ms('--exit'));
    });
    if (cleared) setExpanded(false);
    return cleared;
  };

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
              if (event.detail.confirmed === true) void thenFocusTitle(clear);
            }}
          />
        )}
      </div>
      <FlpCard>
        <div ref={content}>
          <div ref={frame}>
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
                description="Sensitive data that Ares AI finds, and skills or tools it blocks, will show up here."
              />
            ) : (
              <ul className="alerts" role="list" ref={list}>
                {alerts
                  .toSorted((a, b) => b.at - a.at)
                  .slice(0, expanded ? undefined : RECENT)
                  .map((alert) => (
                    <AlertRow key={alert.id} alert={alert} />
                  ))}
              </ul>
            )}
          </div>
          {alerts && alerts.length > RECENT && (
            <div className="more">
              <FlpButton aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
                {expanded ? `Show the latest ${RECENT}` : `Show all ${alerts.length}`}
              </FlpButton>
            </div>
          )}
        </div>
      </FlpCard>
    </section>
  );
}
