import { useSyncExternalStore } from 'react';

import { getTraffic } from './api';
import type { Session, TrafficLine } from './api';
import { settle } from './loaded';

const EVERY_MS = 1_000;
export const SECONDS = 60;
// Below this, a connection only says that it is still there.
const QUIET = 300;

export interface Moment {
  at: number;
  // In bytes per second.
  sent: number;
  received: number;
}

export interface Traffic {
  // The newest last. Missing seconds are filled when they are drawn.
  moments: Moment[];
  lines: TrafficLine[];
  // Bytes per second of each line now, by `lineKey`.
  rates: Map<string, Moment>;
  // Sent and received while the window could be seen, by provider.
  totals: Map<string, { sent: number; received: number }>;
  isMeasured: boolean;
  error?: string;
}

export const lineKey = ({ app, provider, session }: Pick<TrafficLine, 'app' | 'provider' | 'session'>) => `${app} ${provider} ${session}`;
export const isMoving = (moment?: Moment) => moment !== undefined && moment.sent + moment.received >= QUIET;

let now: Traffic = { moments: [], lines: [], rates: new Map(), totals: new Map(), isMeasured: false };
let timer: number | undefined;
let isLooking = false;
const listeners = new Set<() => void>();

async function look() {
  if (document.hidden || isLooking) return;
  isLooking = true;
  const { value, error } = await settle(getTraffic());
  isLooking = false;
  const at = Date.now();
  if (!value) {
    now = { ...now, lines: [], rates: new Map(), error };
  } else {
    const { millis, isStarting } = value;
    // Until the providers are known, all addresses would look like others.
    const lines = isStarting ? value.lines.filter(({ provider }) => provider !== null) : value.lines;
    const perSecond = (bytes: number) => (millis ? (bytes * 1000) / millis : 0);
    const rates = new Map<string, Moment>();
    const totals = new Map(now.totals);
    const sum: Moment = { at, sent: 0, received: 0 };
    for (const line of lines) {
      const key = lineKey(line);
      const [sent, received] = [perSecond(line.sent), perSecond(line.received)];
      const rate = rates.get(key);
      rates.set(key, { at, sent: sent + (rate?.sent ?? 0), received: received + (rate?.received ?? 0) });
      // The graph is only about the providers.
      if (line.provider === null) continue;
      sum.sent += sent;
      sum.received += received;
      const total = totals.get(line.provider);
      totals.set(line.provider, {
        sent: line.sent + (total?.sent ?? 0),
        received: line.received + (total?.received ?? 0),
      });
    }
    const moments = [...now.moments, sum].filter((moment) => moment.at > at - (SECONDS + 1) * 1000);
    now = { moments, lines, rates, totals, isMeasured: now.isMeasured || millis !== null };
  }
  listeners.forEach((changed) => changed());
}

// One look a second for the whole window, and none while nobody can see it.
function subscribe(changed: () => void) {
  listeners.add(changed);
  if (listeners.size === 1) {
    void look();
    timer = window.setInterval(look, EVERY_MS);
  }
  return () => {
    listeners.delete(changed);
    if (listeners.size === 0) clearInterval(timer);
  };
}

export const useTraffic = () => useSyncExternalStore(subscribe, () => now);

export function rateText(bytes: number) {
  if (bytes < 1024) return `${bytes < 50 ? 0 : (bytes / 1024).toFixed(1)} KB/s`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB/s`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB/s`;
}

// Undefined when the session has no connection that Ares AI can tell apart.
export function useSessionRate({ app, sessionId, provider }: Session) {
  const { rates, isMeasured } = useTraffic();
  return isMeasured ? rates.get(lineKey({ app, provider, session: sessionId })) : undefined;
}
