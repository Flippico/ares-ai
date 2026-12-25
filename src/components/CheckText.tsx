import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpTextarea } from '@flippico/design-system/textarea';
import { useRef, useState } from 'react';

import { checkText } from '../api';
import type { Finding } from '../api';
import { settle } from '../loaded';
import type { Loaded } from '../loaded';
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

  const check = async () => {
    if (!text.trim()) return;
    const current = ++latest.current;
    const next = await settle(checkText(text));
    if (current === latest.current) setResult(next);
  };

  return (
    <section aria-labelledby="check-title">
      <div className="section-head">
        <h2 id="check-title">Check a text</h2>
      </div>
      <FlpCard>
        <div className="check">
          <FlpTextarea
            label="Text to check"
            helpText="Checked on this Mac and not saved."
            rows={3}
            value={text}
            onInput={(event) => {
              latest.current++;
              setText(event.currentTarget.value);
              setResult({});
            }}
          />
          <div className="check-actions">
            <FlpButton disabled={!text.trim()} onClick={() => void check()}>
              Check
            </FlpButton>
            <span className="grow" role="status">
              {summary(result)}
            </span>
          </div>
          {result.value && result.value.length > 0 && <Findings findings={result.value} />}
        </div>
      </FlpCard>
    </section>
  );
}
