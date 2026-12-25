import { FlpBadge } from '@flippico/design-system/badge';

import type { Finding, Severity } from '../api';

const severities = {
  critical: { label: 'Critical', variant: 'danger' },
  high: { label: 'High', variant: 'danger' },
  medium: { label: 'Medium', variant: 'warning' },
  low: { label: 'Low', variant: 'neutral' },
} as const satisfies Record<Severity, { label: string; variant: string }>;

export function Findings({ findings }: { findings: Finding[] }) {
  return (
    <ul className="findings" role="list">
      {findings.map((finding, index) => (
        <li key={index}>
          <FlpBadge variant={severities[finding.severity].variant}>
            {severities[finding.severity].label}
          </FlpBadge>
          <span>{finding.label}</span>
          <code>{finding.preview}</code>
        </li>
      ))}
    </ul>
  );
}
