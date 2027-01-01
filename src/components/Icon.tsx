import type { ReactNode } from 'react';

import type { IconName } from '../alertText';

type PageIcon = 'activity' | 'sessions' | 'apps' | 'skills' | 'commands' | 'files' | 'services' | 'tools' | 'text';
type Name = IconName | 'chevron' | 'back' | 'down' | 'search' | 'more' | 'plus' | 'settings' | 'none' | 'off' | 'refresh' | 'shield' | 'tick' | PageIcon;

const OCTAGON = 'M5.1 1.5h5.8l3.6 3.6v5.8l-3.6 3.6H5.1l-3.6-3.6V5.100z';
const TRIANGLE = 'M8 2.200 14.600 13.500H1.400z';
const mark = { stroke: 'var(--icon-mark)' };

const shapes: Record<Name, ReactNode> = {
  warning: (
    <>
      <path d={TRIANGLE} fill="currentColor" />
      <path d="M8 6.500v3M8 11.600v.1" style={mark} />
    </>
  ),
  'warning-outline': (
    <>
      <path d={TRIANGLE} />
      <path d="M8 6.500v3M8 11.500v.1" />
    </>
  ),
  stop: (
    <>
      <path d={OCTAGON} fill="currentColor" />
      <path d="m5.900 5.900 4.200 4.200m0-4.200-4.200 4.200" style={mark} />
    </>
  ),
  'stop-outline': (
    <>
      <path d={OCTAGON} />
      <path d="M8 4.800v3.700M8 11v.1" />
    </>
  ),
  lock: (
    <>
      <rect x="2.500" y="7" width="11" height="7.500" rx="1.500" />
      <path d="M5 7V4.500a3 3 0 0 1 6 0V7" />
    </>
  ),
  cross: (
    <>
      <circle cx="8" cy="8" r="6.500" />
      <path d="m5.900 5.900 4.200 4.200m0-4.200-4.200 4.200" />
    </>
  ),
  info: (
    <>
      <circle cx="8" cy="8" r="6.500" />
      <path d="M8 7.300v3.700M8 5v.1" />
    </>
  ),
  check: (
    <>
      <circle cx="8" cy="8" r="7" fill="currentColor" />
      <path d="m5 8.200 2.100 2.100L11 6.200" style={mark} />
    </>
  ),
  dot: <circle cx="8" cy="8" r="2.500" fill="currentColor" />,
  off: (
    <>
      <circle cx="8" cy="8" r="6.5" />
      <path d="m3.500 12.500 9-9" />
    </>
  ),
  none: <path d="M2.500 8h11" />,
  chevron: <path d="m6 3 5 5-5 5" />,
  back: <path d="m10 3-5 5 5 5" />,
  down: <path d="m3 6 5 5 5-5" />,
  search: (
    <>
      <circle cx="7" cy="7" r="5" />
      <path d="m10.800 10.800 3.700 3.700" />
    </>
  ),
  refresh: (
    <>
      <path d="M13.500 8A5.500 5.500 0 1 1 11.700 3.900" />
      <path d="M13.500 1.800v3.200h-3.200" />
    </>
  ),
  tick: <path d="m3 8.500 3.300 3.300L13 5" />,
  shield: (
    <>
      <path d="M8 1.500 13.500 3.500V8c0 3.200-2.300 5.500-5.500 6.500C4.800 13.500 2.500 11.200 2.500 8V3.500z" />
      <path d="m5.700 7.900 1.700 1.700 3-3.200" />
    </>
  ),
  activity: <path d="M1.500 8.500h2.700L6.500 3l3.300 10 2-4.500h2.700" />,
  sessions: <path d="M2 3h12v8H8l-3.500 2.800V11H2zM8 8.800V5.200M6.300 6.800 8 5.100l1.700 1.700" />,
  apps: (
    <>
      <circle cx="8" cy="3.500" r="2" />
      <circle cx="3.500" cy="12.300" r="2" />
      <circle cx="12.500" cy="12.300" r="2" />
      <path d="M7.100 5.300 4.400 10.500M8.900 5.300l2.700 5.200" />
    </>
  ),
  skills: <path d="M7 2.500 8.500 6.500 12.500 8 8.500 9.500 7 13.500 5.500 9.500 1.500 8l4-1.500zM12.800 1.800v2.800M11.400 3.200h2.800" />,
  commands: (
    <>
      <rect x="1.500" y="2.500" width="13" height="11" rx="2" />
      <path d="m4.500 6 2 2-2 2M8.500 10.300h3" />
    </>
  ),
  files: <path d="M1.500 11.800V4.200a1.200 1.200 0 0 1 1.200-1.200h3.200l1.600 2h5.800a1.200 1.200 0 0 1 1.200 1.200v5.600a1.200 1.200 0 0 1-1.200 1.200H2.700a1.200 1.200 0 0 1-1.200-1.200z" />,
  services: <path d="M5.500 1.500v3M10.500 1.500v3M3.500 4.500h9v2.700a4.500 4.500 0 0 1-9 0zM8 11.700v2.800" />,
  tools: (
    <>
      <path d="M1.500 5h6.200M11.700 5h2.800M1.500 11h2.800M8.300 11h6.200" />
      <circle cx="9.700" cy="5" r="2" />
      <circle cx="6.300" cy="11" r="2" />
    </>
  ),
  text: <path d="M1.500 5V3A1.500 1.500 0 0 1 3 1.500h2M11 1.500h2A1.500 1.500 0 0 1 14.500 3v2M14.500 11v2a1.500 1.500 0 0 1-1.500 1.500h-2M5 14.500H3A1.500 1.500 0 0 1 1.500 13v-2M4.500 6.300h7M4.500 9.700h4.500" />,
  more: <path d="M3 8h.01M8 8h.01M13 8h.01" />,
  plus: <path d="M8 2.500v11M2.500 8h11" />,
  settings: (
    <>
      <circle cx="8" cy="8" r="2.300" />
      <path d="M8 1.500v1.800m0 9.400v1.800M1.500 8h1.800m9.400 0h1.800M3.400 3.400l1.300 1.300m6.600 6.600 1.300 1.300m0-9.200-1.300 1.300m-6.600 6.600-1.300 1.300" />
    </>
  ),
};

export function Icon({ name, size = 14, slot }: { name: Name; size?: number; slot?: string }) {
  return (
    <svg
      slot={slot}
      className="icon"
      data-icon={name}
      viewBox="0 0 16 16"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {shapes[name]}
    </svg>
  );
}

export function Mark({ size = 16 }: { size?: number }) {
  return (
    <svg className="mark" viewBox="0 0 64 64" width={size} height={size} aria-hidden="true">
      <path fill="currentColor" d="M10 54 28 10h8l18 44h-8.500L32 20.500 18.500 54z" />
      <path className="mark-line" d="M0 35h64v6H0z" />
    </svg>
  );
}
