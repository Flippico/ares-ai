import { FlpButton } from '@flippico/design-system/button';
import { FlpSkeleton } from '@flippico/design-system/skeleton';

import { describeDamage, isDamaged } from '../damage';
import { focusHeading } from '../nav';
import type { Ares } from '../useAres';
import { DamageDetails } from './DamageDetails';

// Shown in place of the rules while they load, or when they can't be loaded.
export function PolicyProblem({ ares }: { ares: Ares }) {
  const { error } = ares.policy;
  if (error === undefined) return <FlpSkeleton size="s" lines={5} />;

  // The button goes away on success, so focus moves to the heading.
  const thenFocusHeading = async (action: () => Promise<boolean>) => {
    if (await action()) focusHeading();
  };
  // Damaged settings make both loads fail, damaged choices only this one.
  const damage = isDamaged(error)
    ? describeDamage(error, isDamaged(ares.status.error) ? 'settings' : 'choices')
    : undefined;

  return (
    <>
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        {damage?.title ?? 'Can’t load your rules'}
      </h2>
      <p className="muted lead">{damage?.text ?? error}</p>
      {damage && <DamageDetails more={damage.more} file={damage.file} />}
      <div className="more">
        {damage ? (
          <FlpButton variant="primary" onClick={() => void thenFocusHeading(ares.reset)}>
            Use safe settings
          </FlpButton>
        ) : (
          <FlpButton onClick={() => void thenFocusHeading(ares.retryPolicy)}>Try again</FlpButton>
        )}
      </div>
    </>
  );
}
