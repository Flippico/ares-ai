import { FlpBadge } from '@flippico/design-system/badge';
import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpEmpty } from '@flippico/design-system/empty';
import { FlpPopconfirm } from '@flippico/design-system/popconfirm';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { useCallback, useEffect, useRef, useState } from 'react';

import { getSkill } from '../api';
import type { Approval, SkillDetail, SkillFinding, SkillSummary, Skills } from '../api';
import { time } from '../describe';
import { settle } from '../loaded';
import type { Loaded } from '../loaded';
import { ruleText } from '../rules';
import { severities, sourceTitle, visible } from '../skills';
import { ShowMore } from './ShowMore';
import { APPROVING, RECORD } from './SkillGroups';

const EXCERPT = 600;
const order = Object.keys(severities);
const changes = { added: 'Added', changed: 'Changed', removed: 'Removed' } as const;

function stateText({ state, approvedAt, uncheckedReason, changes: files }: SkillDetail) {
  const date = approvedAt === null ? '' : ` on ${time.format(approvedAt)}`;
  switch (state) {
    case 'new':
      return 'You haven’t approved this skill yet.';
    case 'changed':
      return files.length > 0
        ? `This skill changed after you approved it${date}.`
        : `Something new was found since you approved it${date}. Its files haven’t changed.`;
    case 'approved':
      return `You approved this skill${date}. Its files haven’t changed since then.`;
    case 'unchecked':
      return `Ares AI can’t check this skill. ${uncheckedReason ?? ''}`.trim();
  }
}

function Finding({ finding: { rule, severity, file, line, excerpt } }: { finding: SkillFinding }) {
  const { title, why } = ruleText(rule);
  const text = excerpt === null ? '' : visible(excerpt);
  return (
    <li>
      <div className="finding-head">
        <FlpBadge variant={severities[severity].variant}>{severities[severity].label}</FlpBadge>
        <strong>{visible(title)}</strong>
      </div>
      <p>{why}</p>
      {file && (
        <p className="muted">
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

interface DetailsProps {
  skill: SkillDetail;
  onApprove: (approval: Approval) => void;
  onTurnOff: (off: boolean) => void;
}

function Details({ skill, onApprove, onTurnOff }: DetailsProps) {
  const { id, checksum, state, findings, domains, canTurnOff, turnedOff } = skill;
  const sorted = findings.toSorted(
    (a, b) => order.indexOf(a.severity) - order.indexOf(b.severity),
  );
  const canApprove = checksum !== null && (state === 'new' || state === 'changed');

  return (
    <>
      <FlpCard>
        <p>{stateText(skill)}</p>
        {turnedOff && <p>It is turned off.</p>}
        <p className="muted">
          Folder: <code dir="ltr">{visible(skill.folder)}</code>
        </p>
        <div className="skill-actions">
          {canApprove && (
            <FlpPopconfirm
              label="Approve"
              question="Approve this skill?"
              confirm="Approve"
              onFlpAction={(event) => {
                if (event.detail.confirmed === true) onApprove({ id, checksum });
              }}
            >
              <div className="confirm">
                <p>{APPROVING}</p>
                <p className="muted">{RECORD}</p>
              </div>
            </FlpPopconfirm>
          )}
          {canTurnOff && (
            <FlpPopconfirm
              label={turnedOff ? 'Turn on' : 'Turn off'}
              question={turnedOff ? 'Turn this skill on?' : 'Turn this skill off?'}
              confirm={turnedOff ? 'Turn on' : 'Turn off'}
              onFlpAction={(event) => {
                if (event.detail.confirmed === true) onTurnOff(!turnedOff);
              }}
            >
              <div className="confirm">
                <p>
                  This applies to every skill with this name, except skills from plugins. Ares AI
                  changes your Claude Code settings, not the skill.
                </p>
                {!turnedOff && <p>Sessions that are already open may still know the skill.</p>}
              </div>
            </FlpPopconfirm>
          )}
        </div>
        {!canTurnOff && skill.source.kind === 'plugin' && (
          <p className="muted">
            To turn this skill off, turn off its plugin. Type /plugin in Claude Code.
          </p>
        )}
      </FlpCard>
      {(findings.length > 0 || state !== 'unchecked') && (
        <FlpCard>
          <h2>What was found</h2>
          {findings.length > 0 ? (
            <ShowMore items={sorted} className="skill-findings" label="What was found">
              {(finding, index) => <Finding key={index} finding={finding} />}
            </ShowMore>
          ) : (
            <p>Nothing found. This doesn’t prove that a skill is harmless.</p>
          )}
        </FlpCard>
      )}
      {skill.changes.length > 0 && (
        <FlpCard>
          <h2>Files that changed since you approved it</h2>
          <ShowMore items={skill.changes} className="plain" label="Changed files">
            {({ path, change }) => (
              <li key={path}>
                {changes[change]} <code dir="ltr">{visible(path)}</code>
              </li>
            )}
          </ShowMore>
        </FlpCard>
      )}
      {domains.length > 0 && (
        <FlpCard>
          <h2>Outside addresses</h2>
          <p className="muted">The skill mentions these addresses. Ares AI didn’t open them.</p>
          <ShowMore items={domains} className="plain" label="Outside addresses">
            {(domain) => (
              <li key={domain}>
                <code dir="ltr">{visible(domain)}</code>
              </li>
            )}
          </ShowMore>
        </FlpCard>
      )}
    </>
  );
}

interface Props {
  summary: SkillSummary;
  // Loaded again whenever the list is.
  list: Skills;
  onBack: () => void;
  onApprove: (items: Approval[]) => Promise<boolean>;
  onTurnOff: (id: string, off: boolean) => Promise<boolean>;
}

export function SkillPage({ summary: { id, name, source }, list, onBack, onApprove, onTurnOff }: Props) {
  const [{ value: skill, error }, setDetail] = useState<Loaded<SkillDetail>>({});
  const [replaced, setReplaced] = useState(false);
  const title = useRef<HTMLHeadingElement>(null);
  const shown = useRef<string | null>(undefined);
  const latest = useRef(0);

  const load = useCallback(async () => {
    const current = ++latest.current;
    const next = await settle(getSkill(id));
    if (current !== latest.current) return false;
    if (next.value) {
      const { checksum } = next.value;
      if (shown.current !== undefined && shown.current !== checksum) setReplaced(true);
      shown.current = checksum;
    }
    setDetail(next);
    return next.error === undefined;
  }, [id]);

  useEffect(() => {
    void load();
    return () => {
      latest.current++;
    };
  }, [load, list]);

  useEffect(() => {
    window.scrollTo(0, 0);
    title.current?.focus({ preventScroll: true });
  }, []);

  // The button that was used changes or goes away, so focus moves to the heading.
  const thenFocusTitle = async (action: Promise<boolean>) => {
    if (!(await action)) return;
    setReplaced(false);
    title.current?.focus();
  };

  return (
    <div className="view" aria-busy={!skill && error === undefined}>
      <div>
        <FlpButton size="s" onClick={onBack}>
          Back to all skills
        </FlpButton>
      </div>
      <div className="skill-title">
        <h1 ref={title} tabIndex={-1}>
          <bdi>{visible(name)}</bdi>
        </h1>
        <p className="muted">
          <bdi>{sourceTitle(source)}</bdi>
        </p>
        <p className="notice" role="status">
          {replaced && 'This skill changed while it was open. Look at it again before you approve it.'}
        </p>
      </div>
      {error !== undefined ? (
        <FlpCard>
          <FlpEmpty layout="compact" size="s" heading="Can’t load this skill" description={error}>
            <FlpButton onClick={() => void thenFocusTitle(load())}>Try again</FlpButton>
          </FlpEmpty>
        </FlpCard>
      ) : !skill ? (
        <FlpCard>
          <FlpSkeleton size="s" lines={5} />
        </FlpCard>
      ) : (
        <Details
          skill={skill}
          onApprove={(approval) => void thenFocusTitle(onApprove([approval]))}
          onTurnOff={(off) => void thenFocusTitle(onTurnOff(id, off))}
        />
      )}
    </div>
  );
}
