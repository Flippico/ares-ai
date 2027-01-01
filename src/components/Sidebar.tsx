import { useLayoutEffect, useRef, useState } from 'react';

import type { Nav, Page } from '../nav';
import { pageTitles } from '../nav';
import { count } from '../skills';
import type { Ares } from '../useAres';
import { ActivityGraph } from './ActivityGraph';
import { AppLogo } from './AppLogo';
import { wireOf } from './AppsPage';
import { Icon, Mark } from './Icon';
import { TrafficBadge } from './LiveTraffic';
import { ProtectionCard } from './ProtectionCard';
import { SideReplaceSwitch } from './ReplaceSwitch';
import { stateWords } from './ToolMap';
import { Version } from './Version';

const uses: Page[] = ['skills', 'commands', 'files', 'services', 'tools'];
const others: Page[] = ['check', 'settings'];

interface Badge {
  value: number;
  text: string;
  tone?: 'warning' | 'danger';
}

interface Props {
  ares: Ares;
  nav: Nav;
  // Missing while they are not known.
  needs?: number;
  reviews?: number;
  // AI tools that need the user.
  troubled?: number;
}

export function Sidebar({ ares, nav, needs = 0, reviews = 0, troubled = 0 }: Props) {
  const current = nav.place.page;
  const list = useRef<HTMLElement>(null);
  const [top, setTop] = useState<number>();
  // It appears in its place, and slides only from there.
  const [moves, setMoves] = useState(false);

  useLayoutEffect(() => {
    const frame = list.current;
    if (!frame) return undefined;
    const place = () => {
      const item = frame.querySelector('[aria-current]');
      if (item) setTop(item.getBoundingClientRect().top - frame.getBoundingClientRect().top);
    };
    place();
    // The last items stand at the bottom of the window.
    const observer = new ResizeObserver(place);
    observer.observe(frame);
    return () => observer.disconnect();
  }, [current]);

  const badges: Partial<Record<Page, Badge>> = {
    activity: { value: needs, text: count(needs, 'item needs you', 'items need you') },
    apps: { value: troubled, text: count(troubled, 'tool needs you', 'tools need you'), tone: 'warning' },
    skills: { value: reviews, text: `${reviews} to review`, tone: 'danger' },
  };
  const link = (page: Page) => {
    const badge = badges[page];
    return (
      <li key={page}>
        <button
          type="button"
          className="nav-item"
          data-key={`nav:${page}`}
          aria-current={current === page ? 'page' : undefined}
          onClick={() => {
            setMoves(true);
            nav.go(page);
          }}
        >
          <span className="nav-icon">
            <Icon name={page === 'check' ? 'text' : page} size={15} />
          </span>
          <span className="grow">{pageTitles[page]}</span>
          {page === 'sessions' && <TrafficBadge />}
          {badge && badge.value > 0 && (
            <span className="nav-badge" key={badge.value} data-tone={badge.tone} title={badge.text}>
              <span aria-hidden="true">{badge.value}</span>
              <span className="sr-only">, {badge.text}</span>
            </span>
          )}
        </button>
      </li>
    );
  };
  const tools = ares.apps.value?.filter(({ found }) => found) ?? [];

  return (
    <div className="sidebar" data-tauri-drag-region>
      <p className="brand" data-tauri-drag-region>
        <Mark size={20} />
        Ares AI
      </p>
      <div className="side-card">
        <ProtectionCard ares={ares} onDetails={nav.home} />
        <SideReplaceSwitch ares={ares} nav={nav} />
        {tools.length > 0 && (
          <div className="side-tools" role="group" aria-label="AI tools on this Mac">
            {tools.map((app) => {
              const kind = wireOf(app);
              const label = `${app.name}: ${stateWords[kind].text}`;
              return (
                <button
                  key={app.id}
                  type="button"
                  className="side-tool"
                  data-kind={kind}
                  data-key={`tool:${app.id}`}
                  aria-label={label}
                  title={label}
                  onClick={() => {
                    setMoves(true);
                    if (current === 'apps') nav.select(app.id);
                    else nav.open({ page: 'apps', item: app.id });
                  }}
                >
                  <AppLogo id={app.id} size={16} />
                </button>
              );
            })}
          </div>
        )}
      </div>
      <nav aria-label="Views" ref={list}>
        {top !== undefined && (
          <span
            className="nav-mark"
            data-moves={moves}
            style={{ transform: `translateY(${top}px)` }}
            aria-hidden="true"
          />
        )}
        <ul role="list">
          {link('activity')}
          {link('sessions')}
          {link('apps')}
        </ul>
        <h2 id="uses">What AI may use</h2>
        <ul role="list" aria-labelledby="uses">
          {uses.map(link)}
        </ul>
        {ares.alerts.value && (
          <ActivityGraph
            alerts={ares.alerts.value}
            onOpen={() => {
              setMoves(true);
              nav.go('activity');
            }}
          />
        )}
        <ul role="list" className="nav-end">
          {others.map(link)}
        </ul>
      </nav>
      <Version />
    </div>
  );
}
