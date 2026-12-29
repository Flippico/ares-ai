import { FlpButton } from '@flippico/design-system/button';

import type { Ares } from '../useAres';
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
  const { protection: view, protectAll } = ares;
  const { leaving, cover, beam } = useLeaving(view);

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
      {view.hasSwitch ? (
        <Switch
          label="Protection"
          checked={view.state !== 'off'}
          disabled={view.isLocked}
          onChange={protectAll}
        />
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
