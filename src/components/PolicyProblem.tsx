import { FlpButton } from '@flippico/design-system/button';

import { isDamaged } from '../damage';
import { focusHeading } from '../nav';
import type { Ares } from '../useAres';
import { Damaged } from './Damaged';

// Shown in place of the rules when they can't be loaded.
export function PolicyProblem({ ares }: { ares: Ares }) {
  const { error } = ares.policy;
  if (error === undefined) return null;
  if (isDamaged(error)) {
    // Damaged settings make both loads fail, damaged rules only this one.
    return <Damaged ares={ares} error={error} what={isDamaged(ares.status.error) ? 'settings' : 'choices'} />;
  }
  return (
    <LoadProblem title="Can’t load your rules" error={error} onRetry={ares.retryPolicy} />
  );
}

interface Props {
  title: string;
  error: string;
  onRetry: () => Promise<boolean>;
}

export function LoadProblem({ title, error, onRetry }: Props) {
  return (
    <>
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        {title}
      </h2>
      <p className="muted lead">{error}</p>
      <FlpButton
        className="section-action"
        onClick={() => void onRetry().then((loaded) => loaded && focusHeading())}
      >
        Try again
      </FlpButton>
    </>
  );
}
