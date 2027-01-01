import type { SkillSeverity } from '../api';
import { severities } from '../skills';
import { Badge } from './Badge';

export function SeverityBadge({ severity }: { severity: SkillSeverity }) {
  const { label, variant, icon } = severities[severity];
  return (
    <Badge icon={icon} variant={variant}>
      {label}
    </Badge>
  );
}
