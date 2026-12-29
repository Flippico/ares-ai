import { FlpButton } from '@flippico/design-system/button';
import { useEffect, useRef, useState } from 'react';

import { revealValues } from '../api';
import type { Alert, Revealed } from '../api';
import { settle } from '../loaded';
import type { Loaded } from '../loaded';
import { visible } from '../skills';

interface Props {
  alert: Alert;
  // The name of the AI tool.
  app: string;
}

// What was found, with most of each value hidden until the user asks to see it. The values stay in
// this component, so they are gone as soon as the page is, or the window.
export function FoundValues({ alert, app }: Props) {
  const { id, findings, action } = alert;
  const [shown, setShown] = useState<Loaded<Revealed[]>>();
  const [isLoading, setIsLoading] = useState(false);
  const latest = useRef(0);
  const wasSeen = action === 'exposed' || action === 'warned';
  const canShow = wasSeen && alert.app === 'claude';
  const values = shown?.value;
  const isShown = values !== undefined && values.length > 0;
  const isOne = findings.length === 1;

  // Closing the window only hides it, so the values would still be there when it opens again.
  useEffect(() => {
    const hide = () => {
      if (!document.hidden) return;
      latest.current++;
      setShown(undefined);
      setIsLoading(false);
    };
    document.addEventListener('visibilitychange', hide);
    return () => document.removeEventListener('visibilitychange', hide);
  }, []);

  const toggle = async () => {
    const current = ++latest.current;
    if (isShown) {
      setShown(undefined);
      return;
    }
    setIsLoading(true);
    const next = await settle(revealValues(id));
    if (current !== latest.current) return;
    setIsLoading(false);
    setShown(next);
  };

  return (
    <div className="found">
      {isShown ? (
        <ul className="revealed" role="list">
          {values.map(({ label, before, value, after }, index) => (
            <li key={index}>
              {label}
              <pre dir="ltr">
                {visible(before)}
                <mark>{visible(value)}</mark>
                {visible(after)}
              </pre>
            </li>
          ))}
        </ul>
      ) : (
        <ul className="found-values" role="list">
          {findings.map(({ label, preview }, index) => (
            <li key={index}>
              {label} <code>{preview}</code>
            </li>
          ))}
        </ul>
      )}
      {canShow && (
        <FlpButton size="s" aria-expanded={isShown} disabled={isLoading} onClick={() => void toggle()}>
          {isShown ? 'Hide' : shown ? 'Try again' : isOne ? 'Show the value' : 'Show the values'}
        </FlpButton>
      )}
      <div role="status">
        {shown?.error !== undefined ? (
          <p className="muted small">{shown.error}</p>
        ) : values?.length === 0 ? (
          <p className="muted small">
            Can’t find {isOne ? 'it' : 'them'} in your {app} conversation any more. Ares AI itself never stores values.
          </p>
        ) : (
          values && (
            <p className="muted small">
              Read just now from your {app} conversation on this Mac. Ares AI doesn’t store {isOne ? 'it' : 'them'}.
            </p>
          )
        )}
      </div>
      {wasSeen && !canShow && (
        <p className="muted small">
          Ares AI doesn’t store values, so look in your {app} conversation to see {isOne ? 'it' : 'them'}.
        </p>
      )}
    </div>
  );
}
