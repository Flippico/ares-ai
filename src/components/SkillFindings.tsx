import { FlpButton } from '@flippico/design-system/button';

import type { SkillDetail, SkillFinding } from '../api';
import { ruleText } from '../rules';
import { visible } from '../skills';
import { SeverityBadge } from './SeverityBadge';
import { ShowMore } from './ShowMore';
import type { Spot } from './SkillReview';

const EXCERPT = 600;

interface FindingProps {
  finding: SkillFinding;
  // Missing when the file can't be shown.
  onReview?: (spot: Spot) => void;
}

function Finding({ finding: { rule, severity, file, line, excerpt }, onReview }: FindingProps) {
  const { title, why } = ruleText(rule);
  const text = excerpt === null ? '' : visible(excerpt);
  return (
    <li>
      <div className="finding-head">
        <SeverityBadge severity={severity} />
        <strong>{visible(title)}</strong>
      </div>
      <p>{why}</p>
      {file && (
        <p className="muted small">
          {onReview && line !== null ? (
            <FlpButton
              variant="text"
              size="s"
              className="text-link"
              aria-haspopup="dialog"
              onClick={(event) => {
                // The dialog gives focus back to what had it when it opened.
                event.currentTarget.focus();
                onReview({ file, line });
              }}
            >
              <code dir="ltr">{visible(file)}</code>, line {line}
            </FlpButton>
          ) : (
            <>
              <code dir="ltr">{visible(file)}</code>
              {line !== null && `, line ${line}`}
            </>
          )}
        </p>
      )}
      {text && (
        <figure className="excerpt">
          <figcaption>Text from the skill, not from Ares AI</figcaption>
          <pre dir="auto">{text.length > EXCERPT ? `${text.slice(0, EXCERPT)}…` : text}</pre>
        </figure>
      )}
    </li>
  );
}

interface Props {
  skill: SkillDetail;
  onReview: (spot: Spot) => void;
}

export function SkillFindings({ skill: { findings, state, files }, onReview }: Props) {
  if (findings.length === 0 && state === 'unchecked') return null;
  const isSerious = findings.some(({ severity }) => severity === 'critical' || severity === 'high');
  return (
    <section className="detail-section findings">
      <h3>What was found</h3>
      {findings.length > 0 && (
        <ShowMore items={findings} className="skill-findings" label="What was found">
          {(finding, index) => (
            <Finding
              key={index}
              finding={finding}
              onReview={files.includes(finding.file) ? onReview : undefined}
            />
          )}
        </ShowMore>
      )}
      {!isSerious && (
        <p className="muted">
          {findings.length > 0 ? 'No serious findings.' : 'Nothing found.'} This doesn’t prove that a
          skill is harmless.
        </p>
      )}
    </section>
  );
}
