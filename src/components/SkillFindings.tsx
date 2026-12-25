import type { SkillDetail, SkillFinding } from '../api';
import { ruleText } from '../rules';
import { visible } from '../skills';
import { SeverityBadge } from './SeverityBadge';
import { ShowMore } from './ShowMore';

const EXCERPT = 600;

function Finding({ finding: { rule, severity, file, line, excerpt } }: { finding: SkillFinding }) {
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
          <code dir="ltr">{visible(file)}</code>
          {line !== null && `, line ${line}`}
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

export function SkillFindings({ skill: { findings, state } }: { skill: SkillDetail }) {
  if (findings.length === 0 && state === 'unchecked') return null;
  const isSerious = findings.some(({ severity }) => severity === 'critical' || severity === 'high');
  return (
    <section className="detail-section findings">
      <h3>What was found</h3>
      {findings.length > 0 && (
        <ShowMore items={findings} className="skill-findings" label="What was found">
          {(finding, index) => <Finding key={index} finding={finding} />}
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
