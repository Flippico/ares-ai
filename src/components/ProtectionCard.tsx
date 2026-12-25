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
        <Icon name={state === 'protected' ? 'check' : state === 'off' ? 'none' : 'warning'} />
      )}
      {label}
    </span>
  );
}

export function ProtectionCard({ ares, onDetails }: { ares: Ares; onDetails: () => void }) {
  const { status, protect } = ares;
  const view = describeProtection(status);
  const { leaving, cover, beam } = useLeaving(view);
  const isBroken = status.value?.protection === 'broken' && view.action?.on === true;
  const isSimple = view.state === 'protected' || view.state === 'off';

  return (
    <div className="protection scanned">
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
      {isSimple ? (
        <Switch label="Protection" checked={view.state === 'protected'} onChange={protect} />
      ) : isBroken ? (
        <FlpButton size="s" variant="primary" onClick={() => void protect(true)}>
          Repair
        </FlpButton>
      ) : (
        view.state === 'attention' && (
          <FlpButton size="s" data-key="protection-details" onClick={onDetails}>
            Details
          </FlpButton>
        )
      )}
    </div>
  );
}
