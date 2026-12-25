import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpTextarea } from '@flippico/design-system/textarea';
import { useLayoutEffect, useRef, useState } from 'react';

import { checkText } from '../api';
import type { Finding } from '../api';
import { settle } from '../loaded';
import type { Loaded } from '../loaded';
import { cancelAll, fade, ms, reducedMotion, sweep, wait } from '../motion';
import { Findings } from './Findings';

function summary({ value, error }: Loaded<Finding[]>) {
  if (error !== undefined) return `Couldn’t check the text. ${error}`;
  if (!value) return '';
  if (value.length === 0) return 'No sensitive data found.';
  return value.length === 1 ? 'Found 1 item.' : `Found ${value.length} items.`;
}

export function CheckText() {
  const [text, setText] = useState('');
  const [result, setResult] = useState<Loaded<Finding[]>>({});
  const latest = useRef(0);
  const field = useRef<HTMLDivElement>(null);
  const beam = useRef<HTMLSpanElement>(null);
  const scanning = useRef<Animation[]>([]);
  const outcome = useRef<HTMLSpanElement>(null);
  const findings = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (!result.value && result.error === undefined) return;
    const parts = [outcome.current, findings.current].filter((part) => part !== null);
    const animations = parts.map((part) => fade(part, 0, 1, '--reveal'));
    return () => cancelAll(animations);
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
    <section aria-labelledby="check-title">
      <div className="section-head">
        <h2 id="check-title">Check a text</h2>
      </div>
      <FlpCard>
        <div className="check">
          <div className="scanned" ref={field}>
            <FlpTextarea
              label="Text to check"
              helpText="Checked on this Mac and not saved."
              rows={3}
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
          <div className="check-actions">
            <FlpButton disabled={!text.trim()} onClick={() => void check()}>
              Check
            </FlpButton>
            <span className="grow" role="status" ref={outcome}>
              {summary(result)}
            </span>
          </div>
          {result.value && result.value.length > 0 && (
            <div ref={findings}>
              <Findings findings={result.value} />
            </div>
          )}
        </div>
      </FlpCard>
    </section>
  );
}
