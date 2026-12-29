import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, KeyboardEvent } from 'react';

import type { AppId } from '../api';
import { AppLogo } from './AppLogo';
import { Icon, Mark } from './Icon';

export type WireKind = 'on' | 'warn' | 'off' | 'missing';

export interface MapTool {
  id: AppId;
  name: string;
  kind: WireKind;
  // Protected, but not everywhere or not in full.
  isLimited: boolean;
}

export const stateWords = {
  on: { icon: 'check', text: 'Protected' },
  warn: { icon: 'warning', text: 'Needs you' },
  off: { icon: 'off', text: 'Off' },
  missing: { icon: 'none', text: 'Not found' },
} as const satisfies Record<WireKind, { icon: string; text: string }>;

const HEIGHT = 88;
// From the wires to the signs: the space above a sign in tools.css.
const REACH = 10;

// Signals would otherwise move all day in a window that nobody looks at.
function useIsWatched() {
  const [isWatched, setIsWatched] = useState(() => document.hasFocus());
  useEffect(() => {
    const watch = () => setIsWatched(true);
    const leave = () => setIsWatched(false);
    window.addEventListener('focus', watch);
    window.addEventListener('blur', leave);
    return () => {
      window.removeEventListener('focus', watch);
      window.removeEventListener('blur', leave);
    };
  }, []);
  return isWatched;
}

function moveAlong(event: KeyboardEvent<HTMLElement>) {
  const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
  const tools = [...event.currentTarget.querySelectorAll<HTMLElement>('.map-tool')];
  const index = tools.indexOf(document.activeElement as HTMLElement);
  if (step === 0 || index < 0) return;
  event.preventDefault();
  tools[index + step]?.focus();
}

interface Props {
  tools: MapTool[];
  selected?: AppId;
  onSelect: (id: AppId) => void;
}

// Ares AI in the middle and a wire to each AI tool. Signals pass only where protection runs.
export function ToolMap({ tools, selected, onSelect }: Props) {
  const frame = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const isWatched = useIsWatched();

  useEffect(() => {
    if (!frame.current) return undefined;
    const observer = new ResizeObserver(([entry]) => entry && setWidth(entry.contentRect.width));
    observer.observe(frame.current);
    return () => observer.disconnect();
  }, []);

  const wire = (index: number) => {
    const from = width / 2;
    const to = ((index + 0.5) / tools.length) * width;
    return `M${from} 0C${from} ${HEIGHT * 0.65} ${to} ${HEIGHT * 0.35} ${to} ${HEIGHT}V${HEIGHT + REACH}`;
  };
  const position = tools.findIndex(({ id }) => id === selected);
  const isAnyOn = tools.some(({ kind }) => kind === 'on');

  return (
    <div className="map" data-watched={isWatched} style={{ '--tools': tools.length } as CSSProperties}>
      <div className="map-hub" data-on={isAnyOn} aria-hidden="true">
        <Mark size={34} />
      </div>
      <div className="map-wires" ref={frame} aria-hidden="true">
        {width > 0 && (
          <svg width={width} height={HEIGHT}>
            {tools.map(({ id, kind }, index) => (
              <g key={id} data-kind={kind} style={{ '--index': index } as CSSProperties}>
                <path className="wire" d={wire(index)} />
                <path className="wire-lit" d={wire(index)} pathLength={1} />
                {kind === 'on' && <path className="wire-signal" d={wire(index)} pathLength={1} />}
              </g>
            ))}
          </svg>
        )}
      </div>
      <ul className="map-tools" role="list" aria-label="AI tools" onKeyDown={moveAlong}>
        {position >= 0 && (
          <li
            className="map-selection"
            role="presentation"
            style={{ transform: `translateX(${position * 100}%)` }}
          />
        )}
        {tools.map(({ id, name, kind, isLimited }) => (
          <li key={id}>
            <button
              type="button"
              className="map-tool"
              data-kind={kind}
              data-key={id}
              aria-current={id === selected ? 'true' : undefined}
              onClick={() => onSelect(id)}
            >
              <span className="map-sign" aria-hidden="true">
                <AppLogo id={id} />
              </span>
              <span className="map-name">{name}</span>
              <span className="map-state">
                <Icon name={stateWords[kind].icon} size={11} />
                {kind === 'on' && isLimited ? 'With limits' : stateWords[kind].text}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
