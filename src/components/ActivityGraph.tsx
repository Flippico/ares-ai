import { useEffect, useState } from 'react';
import type { CSSProperties, KeyboardEvent } from 'react';

import type { Alert } from '../api';
import { formatNumber } from '../skills';

const HOURS = 24;
const HOUR = 3_600_000;
// The backend sends no more than this many, the newest.
const LISTED = 200;
// In pixels, as in frame.css.
const PLOT = 40;
const STUB = 3;
const named = new Set([0, 6, 12, 18, HOURS - 1]);

const hourName = new Intl.DateTimeFormat(undefined, { hour: 'numeric' });

// Ares AI hid it, stopped it or asked first. The rest reached the AI tool.
const caught = new Set<Alert['action']>(['blocked', 'masked', 'denied', 'skill-blocked', 'asked']);

const startOfHour = () => new Date().setMinutes(0, 0, 0);

// The window can stay open for days.
function useHour() {
  const [hour, setHour] = useState(startOfHour);
  useEffect(() => {
    const timer = setInterval(() => setHour(startOfHour()), 60_000);
    return () => clearInterval(timer);
  }, []);
  return hour;
}

function lastHours(alerts: Alert[], hour: number) {
  return Array.from({ length: HOURS }, (_, index) => {
    const from = hour - (HOURS - 1 - index) * HOUR;
    // The newest hour also takes what came since the last tick.
    const to = index === HOURS - 1 ? Infinity : from + HOUR;
    const found = alerts.filter(({ at }) => at >= from && at < to);
    const passed = found.filter(({ action }) => !caught.has(action)).length;
    return { from, total: found.length, passed };
  });
}

const stateOf = ({ total, passed }: { total: number; passed: number }) =>
  passed ? { tone: 'passed', text: 'Some got through' } : total ? { tone: 'caught', text: 'All caught' } : { tone: 'quiet', text: 'Quiet' };

// Each digit is a reel that rolls to its number.
function Reels({ value }: { value: number }) {
  const digits = [...String(value)];
  return (
    <span className="reels" aria-hidden="true">
      {digits.map((digit, index) => (
        // Counted from the right, so that the ones stay the ones.
        <span className="reel" key={digits.length - index}>
          <span style={{ transform: `translateY(${Number(digit) * -10}%)` }}>
            {Array.from({ length: 10 }, (_, each) => (
              <span key={each}>{each}</span>
            ))}
          </span>
        </span>
      ))}
    </span>
  );
}

// What Ares AI found in each of the last hours. Pointing at an hour shows its numbers.
export function ActivityGraph({ alerts, onOpen }: { alerts: Alert[]; onOpen: () => void }) {
  const [picked, setPicked] = useState<number>();
  const hours = lastHours(alerts, useHour());
  const all = hours.reduce(
    (sum, { total, passed }) => ({ total: sum.total + total, passed: sum.passed + passed }),
    { total: 0, passed: 0 },
  );
  const most = Math.max(...hours.map(({ total }) => total), 1);
  // Older ones of this day may be missing.
  const isCut = all.total >= LISTED;
  const period = isCut ? `Latest ${LISTED}` : `Last ${HOURS} hours`;
  const nameOf = (from: number) => `${hourName.format(from)} – ${hourName.format(from + HOUR)}`;
  const hour = picked === undefined ? undefined : hours[picked];
  const shown = hour ?? all;
  const state = stateOf(shown);

  const onKeyDown = (event: KeyboardEvent) => {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    setPicked((now) => (now === undefined ? HOURS - 1 : Math.min(HOURS - 1, Math.max(0, now + step))));
  };

  return (
    <div className="graph">
      <button
        type="button"
        className="graph-button"
        data-key="graph"
        aria-label={`Open Activity. ${period}: ${formatNumber(all.total)} found, ${formatNumber(all.passed)} let through`}
        onClick={onOpen}
        onKeyDown={onKeyDown}
        onBlur={() => setPicked(undefined)}
        onPointerLeave={() => setPicked(undefined)}
      >
        <span className="graph-line">
          <span className="graph-period">{hour ? nameOf(hour.from) : period}</span>
          <span className="graph-state" data-tone={state.tone}>
            {state.text}
          </span>
        </span>
        <span className="graph-plot" data-picking={picked !== undefined}>
          {hours.map(({ from, total, passed }, index) => (
            <span
              className="graph-hour"
              key={from}
              data-picked={picked === index}
              onPointerEnter={() => setPicked(index)}
            >
              <span className="graph-track">
                <span
                  className="graph-bar"
                  data-tone={stateOf({ total, passed }).tone}
                  style={
                    {
                      transform: `translateY(${PLOT - (total ? Math.max(STUB * 2, (total / most) * PLOT) : STUB)}px)`,
                      '--index': index,
                    } as CSSProperties
                  }
                />
              </span>
              {named.has(index) && (
                <span className="graph-name">{String(new Date(from).getHours()).padStart(2, '0')}</span>
              )}
            </span>
          ))}
        </span>
        <span className="graph-line graph-totals">
          <span>
            <Reels value={shown.total} /> found
          </span>
          <span>
            <Reels value={shown.passed} /> let through
          </span>
        </span>
      </button>
      <span className="sr-only" role="status">
        {hour && `${nameOf(hour.from)}: ${formatNumber(hour.total)} found, ${formatNumber(hour.passed)} let through`}
      </span>
      <div className="sr-only">
        <table>
          <caption>Found by hour</caption>
          <thead>
            <tr>
              <th>Hour</th>
              <th>Found</th>
              <th>Let through</th>
            </tr>
          </thead>
          <tbody>
            {hours.map(({ from, total, passed }) => (
              <tr key={from}>
                <th>{nameOf(from)}</th>
                <td>{total}</td>
                <td>{passed}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
