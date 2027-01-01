import { FlpButton } from '@flippico/design-system/button';
import { useEffect, useRef, useState } from 'react';

import { stepsFor, tokenLinks } from '../advice';
import type { Alert } from '../api';
import { namesOf } from '../apps';
import type { Ares } from '../useAres';
import { FoundValues } from './FoundValues';
import { NextTime } from './NextTime';

interface Props {
  alert: Alert;
  ares: Ares;
  onDone: () => void;
}

// Only the user knows whether a value is real, so that is the one question. Each answer leads to
// what is left to do.
export function RealOrNot({ alert, ares, onDone }: Props) {
  const { id, app, findings } = alert;
  const [isReal, setIsReal] = useState(false);
  const [isKnown, setIsKnown] = useState<boolean>();
  const heading = useRef<HTMLHeadingElement>(null);
  const hasAnswered = useRef(false);
  useEffect(() => {
    // The button that had focus is gone.
    if (hasAnswered.current) heading.current?.focus();
  }, [isReal]);

  const name = namesOf(ares.apps.value)(app);
  const isOne = findings.length === 1;
  const answer = (real: boolean) => {
    hasAnswered.current = true;
    setIsReal(real);
    setIsKnown(undefined);
    void ares.setReal(id, real).then(setIsKnown);
  };
  const finish = () => void ares.markDone([id]).then((saved) => saved && onDone());

  if (!isReal) {
    return (
      <section className="ask" key="ask">
        <h3 ref={heading} tabIndex={-1}>
          {isOne ? 'Is this value real?' : 'Are these values real?'}
        </h3>
        <FoundValues alert={alert} app={name} />
        <p className="muted">
          {isOne ? 'It looks' : 'They look'} real to Ares AI, but only you can know. Test data is harmless.
        </p>
        <div className="ask-actions">
          <FlpButton variant="primary" onClick={() => answer(true)}>
            {isOne ? 'Yes, it’s real' : 'Yes, at least one is'}
          </FlpButton>
          <FlpButton onClick={finish}>No, it’s test data</FlpButton>
        </div>
      </section>
    );
  }
  const steps = stepsFor(findings, name);
  return (
    <section className="ask" key="steps">
      <h3 ref={heading} tabIndex={-1}>
        {steps.length === 1 ? 'Do this now' : `Do these ${steps.length} things now`}
      </h3>
      <FoundValues alert={alert} app={name} />
      <ol className="steps">
        {steps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
      <NextTime alert={alert} ares={ares} isKnown={isKnown} />
      <div className="ask-actions">
        {tokenLinks(findings, ares.tokenPages).map(({ site, kind }) => (
          <FlpButton key={kind} onClick={() => void ares.openTokenPage(kind)}>
            Open {site}
          </FlpButton>
        ))}
        <FlpButton variant="primary" onClick={finish}>
          I did this
        </FlpButton>
        <FlpButton onClick={() => answer(false)}>Back</FlpButton>
      </div>
    </section>
  );
}
