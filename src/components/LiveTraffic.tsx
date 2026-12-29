import type { AppId } from '../api';
import { sizeText } from '../sessions';
import { count } from '../skills';
import { SECONDS, isMoving, lineKey, rateText, useTraffic } from '../traffic';
import type { Moment, Traffic } from '../traffic';
import { AppLogo } from './AppLogo';
import { Icon } from './Icon';

// The smallest top of the scale, so that a few bytes don't look like a lot.
const LEAST = 4 * 1024;
const NOTHING: Moment = { at: 0, sent: 0, received: 0 };

const latest = ({ moments }: Traffic) => moments.at(-1) ?? NOTHING;

// The speed now, beside the page in the side menu.
export function TrafficBadge() {
  const { sent, received } = latest(useTraffic());
  if (!isMoving({ at: 0, sent, received })) return null;
  const isSending = sent >= received;
  return (
    <span className="nav-rate" title={`Sent ${rateText(sent)}, received ${rateText(received)}`}>
      {isSending ? '↑' : '↓'} {rateText(isSending ? sent : received)}
    </span>
  );
}

// The last minute: sent goes up from the line, received goes down.
function Graph({ moments }: { moments: Moment[] }) {
  const end = moments.at(-1)?.at ?? Date.now();
  const seconds: Moment[] = Array.from({ length: SECONDS }, () => NOTHING);
  for (const moment of moments) {
    const index = SECONDS - 1 - Math.round((end - moment.at) / 1000);
    const before = seconds[index];
    if (!before) continue;
    // Two looks can fall into one second.
    seconds[index] = {
      at: moment.at,
      sent: Math.max(before.sent, moment.sent),
      received: Math.max(before.received, moment.received),
    };
  }
  const top = Math.max(LEAST, ...seconds.flatMap(({ sent, received }) => [sent, received]));
  const scale = (bytes: number) => `scaleY(${bytes === 0 ? 0 : Math.max(bytes / top, 0.04)})`;
  return (
    <div className="live-graph" aria-hidden="true">
      <span className="live-top">{rateText(top)}</span>
      <div className="live-bars">
        {seconds.map(({ sent, received }, index) => (
          <span
            key={index}
            title={`${SECONDS - 1 - index} seconds ago: sent ${rateText(sent)}, received ${rateText(received)}`}
          >
            <span className="live-sent" style={{ transform: scale(sent) }} />
            <span className="live-received" style={{ transform: scale(received) }} />
          </span>
        ))}
      </div>
      <div className="live-ends">
        <span>1 minute ago</span>
        <span>Now</span>
      </div>
    </div>
  );
}

interface Group {
  name: string;
  isKnown: boolean;
  apps: AppId[];
  programs: number;
  rate: Moment;
}

function groupsOf({ lines, rates }: Traffic): Group[] {
  const groups = new Map<string, Group>();
  const seen = new Set<string>();
  for (const line of lines) {
    const name = line.provider ?? 'Other addresses';
    const group = groups.get(name) ?? {
      name,
      isKnown: line.provider !== null,
      apps: [],
      programs: 0,
      rate: NOTHING,
    };
    if (!group.apps.includes(line.app)) group.apps.push(line.app);
    group.programs += 1;
    const key = lineKey(line);
    const rate = rates.get(key);
    if (rate && !seen.has(key)) {
      seen.add(key);
      group.rate = {
        at: 0,
        sent: group.rate.sent + rate.sent,
        received: group.rate.received + rate.received,
      };
    }
    groups.set(name, group);
  }
  return [...groups.values()].toSorted((a, b) => Number(b.isKnown) - Number(a.isKnown));
}

export function LiveTraffic({ nameOf }: { nameOf: (app: AppId) => string }) {
  const traffic = useTraffic();
  const { moments, totals, isMeasured, error } = traffic;
  const groups = groupsOf(traffic);
  const known = groups.filter(({ isKnown }) => isKnown);
  const { sent, received } = latest(traffic);
  const active = known.filter(({ rate }) => isMoving(rate)).map(({ name }) => name);
  const title =
    error !== undefined
      ? 'Can’t measure the traffic'
      : !isMeasured
        ? 'Measuring…'
        : active.length > 0
          ? `Data is moving: ${active.join(', ')}`
          : known.length > 0
            ? 'Connected, but quiet right now'
            : 'No connection to an AI provider';

  return (
    <section className="summary live" aria-label="Live traffic">
      <div className="live-head">
        <p className="summary-title grow" data-tauri-drag-region>
          {title}
        </p>
        <p className="live-rate" data-kind="sent">
          <strong>{rateText(sent)}</strong> <span className="live-key" /> sent
        </p>
        <p className="live-rate" data-kind="received">
          <strong>{rateText(received)}</strong> <span className="live-key" /> received
        </p>
      </div>
      {error !== undefined ? (
        <p className="muted">{error}</p>
      ) : (
        <div className="live-body">
          <Graph moments={moments} />
          <ul className="live-providers" role="list" aria-label="Where the data goes">
            {groups.map(({ name, isKnown, apps, programs, rate }) => {
              const total = totals.get(name);
              const about = [
                apps.map(nameOf).join(', '),
                count(programs, 'open program', 'open programs'),
                total && total.sent > 0 && `${sizeText(total.sent)} sent so far`,
              ];
              return (
                <li key={name} data-moving={isMoving(rate)}>
                  <span className="live-logo">
                    {isKnown && apps[0] ? <AppLogo id={apps[0]} size={18} /> : <Icon name="services" />}
                  </span>
                  <span className="grow">
                    <strong>{name}</strong>
                    <span className="row-detail">{about.filter(Boolean).join(' · ')}</span>
                  </span>
                  <span className="live-now">
                    <span>↑ {rateText(rate.sent)}</span>
                    <span>↓ {rateText(rate.received)}</span>
                  </span>
                </li>
              );
            })}
          </ul>
        </div>
      )}
      <p className="muted small live-note">
        macOS measures this. The data is encrypted on its way, so this shows how much is sent, not what. Pick a
        session to see what.
      </p>
    </section>
  );
}
