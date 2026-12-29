import { FlpBadge } from '@flippico/design-system/badge';

import type { SkillSeverity } from '../api';
import { severities } from '../skills';
import { Icon } from './Icon';

export function SeverityBadge({ severity }: { severity: SkillSeverity }) {
  const { label, variant, icon } = severities[severity];
  return (
    <FlpBadge className="severity" variant={variant}>
      <span className="badge-content">
        <Icon name={icon} />
        {label}
      </span>
    </FlpBadge>
  );
}
