import type { Finding } from '../api';
import { visible } from '../skills';

export const Placeholder = ({ text }: { text: string }) => (
  <span className="pair-to">
    <span aria-hidden="true">→</span>
    <span className="sr-only">was replaced with</span>
    <code className="placeholder">{visible(text)}</code>
  </span>
);

// A value in short, and what the AI got instead. Alerts from before version 0.9 don't say what that was.
export const Pair = ({ finding, placeholder }: { finding: Finding; placeholder?: string }) => (
  <span className="pair">
    <span>
      {finding.label} <code>{finding.preview}</code>
    </span>
    {placeholder && <Placeholder text={placeholder} />}
  </span>
);
