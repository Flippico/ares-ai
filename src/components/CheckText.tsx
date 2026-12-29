import { FlpButton } from '@flippico/design-system/button';
import { FlpTextarea } from '@flippico/design-system/textarea';
import { useLayoutEffect, useRef, useState } from 'react';

import { checkText } from '../api';
import type { Finding } from '../api';
import { settle } from '../loaded';
import type { Loaded } from '../loaded';
import { cancelAll, fade, ms, reducedMotion, sweep, wait } from '../motion';
import { count } from '../skills';
import { Icon } from './Icon';

function Result({ value, error }: Loaded<Finding[]>) {
  if (error !== undefined) {
    return (
      <p className="save-error">
        <Icon name="stop" />
        <span>
          Couldn’t check the text. Your text is still here.
          <span className="muted small">{error}</span>
        </span>
      </p>
    );
  }
  if (!value) return null;
  if (value.length === 0) {
    return (
      <>
        <h2>No sensitive data found</h2>
        <p className="muted">
          Ares AI looks for known patterns. Read the text yourself before you share it.
        </p>
      </>
    );
  }
  return (
    <>
      <h2>Found {count(value.length, 'value', 'values')}</h2>
      <ul className="found-rows" role="list">
        {value.map(({ label, preview }, index) => (
          <li key={index}>
            <strong className="grow">{label}</strong>
            <code className="muted">{preview}</code>
          </li>
        ))}
      </ul>
    </>
  );
}

export function CheckText({ isNarrow }: { isNarrow: boolean }) {
  const [text, setText] = useState('');
  const [result, setResult] = useState<Loaded<Finding[]>>({});
  const latest = useRef(0);
  const field = useRef<HTMLDivElement>(null);
  const beam = useRef<HTMLSpanElement>(null);
  const scanning = useRef<Animation[]>([]);
  const outcome = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if ((!result.value && result.error === undefined) || !outcome.current) return;
    const animation = fade(outcome.current, 0, 1, '--reveal');
    return () => animation.cancel();
  }, [result]);

  // Resolves when the beam has almost crossed the field, which is when the results may appear.
  const scan = async () => {
    cancelAll(scanning.current);
    if (!beam.current || !field.current || reducedMotion()) return;
    const input = field.current.querySelector('flp-textarea')?.shadowRoot?.querySelector('textarea');
    if (input) {
      const inner = input.getBoundingClientRect();
      const outer = field.current.getBoundingClientRect();
      beam.current.style.top = `${inner.top - outer.top}px`;
      beam.current.style.bottom = `${outer.bottom - inner.bottom}px`;
    }
    scanning.current = sweep(beam.current, '--scan-quick');
    await wait(ms('--scan-quick') * 0.7);
  };

  const check = async () => {
    if (!text.trim()) return;
    const current = ++latest.current;
    const [next] = await Promise.all([settle(checkText(text)), scan()]);
    if (current === latest.current) setResult(next);
  };

  return (
    <div className="check">
      <h1 className="detail-title" data-heading="page" tabIndex={-1}>
        Check a text
      </h1>
      <p className="muted lead">See what Ares AI finds in a text before you share it.</p>
      <div className="scanned check-field" ref={field}>
        <FlpTextarea
          className={text ? 'has-text' : undefined}
          label="Text to check"
          placeholder="Paste a text here"
          helpText="Checked on this Mac and not saved."
          rows={isNarrow ? 4 : 8}
          value={text}
          onInput={(event) => {
            latest.current++;
            cancelAll(scanning.current);
            setText(event.currentTarget.value);
            setResult({});
          }}
        />
        <span className="beam" ref={beam} aria-hidden="true">
          <span />
        </span>
      </div>
      <FlpButton variant="primary" disabled={!text.trim()} onClick={() => void check()}>
        {result.error === undefined ? 'Check' : 'Try again'}
      </FlpButton>
      <div className="check-result" role="status" ref={outcome}>
        <Result {...result} />
      </div>
    </div>
  );
}
