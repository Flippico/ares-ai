import { FlpButton } from '@flippico/design-system/button';

import type { Ares } from '../useAres';
import { describeProtection } from '../protection';
import type { ProtectionView } from '../protection';
import { useLeaving } from '../useLeaving';
import { Icon } from './Icon';
import { Switch } from './Switch';

function State({ view: { state, label } }: { view: ProtectionView }) {
  return (
    <span className="protection-state" data-state={state}>
      {state !== 'loading' && (
        <Icon name={state === 'protected' ? 'check' : state === 'off' ? 'off' : 'warning'} />
      )}
      {label}
    </span>
  );
}

export function ProtectionCard({ ares, onDetails }: { ares: Ares; onDetails: () => void }) {
  const { status, protect } = ares;
  const view = describeProtection(status);
  const { leaving, cover, beam } = useLeaving(view);
  // It is turned on, but needs repair.
  const isBroken = status.value?.protection === 'broken' && view.action?.on === true;
  const hasSwitch = view.state === 'protected' || view.state === 'off' || isBroken;

  return (
    <div className="protection scanned" data-state={view.state}>
      {leaving?.beam && (
        <span className="beam" ref={beam} aria-hidden="true">
          <span />
        </span>
      )}
      <div className="grow">
        <strong>Protection</strong>
        <div className="protection-states">
          <span role="status">
            <State view={view} />
          </span>
          {leaving && (
            <div className="leaving" ref={cover} aria-hidden="true">
              <State view={leaving.view} />
            </div>
          )}
        </div>
      </div>
      {hasSwitch ? (
        <Switch label="Protection" checked={view.state !== 'off'} onChange={protect} />
      ) : (
        view.state === 'attention' &&
        !view.isDamaged && (
          <FlpButton size="s" data-key="protection-details" onClick={onDetails}>
            Details
          </FlpButton>
        )
      )}
    </div>
  );
}
