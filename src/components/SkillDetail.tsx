import { FlpButton } from '@flippico/design-system/button';

import { ai } from '../ai';
import { whenClaude } from '../advice';
import type { SkillDetail as Skill, SkillSummary, Skills } from '../api';
import { shortPath } from '../describe';
import { focusHeading } from '../nav';
import { ruleText } from '../rules';
import { isHeld, isSerious, needsLook, severities, sourceTitle, visible } from '../skills';
import type { FoundRow } from '../skills';
import { entryFor } from '../targets';
import type { Ares } from '../useAres';
import { useSkill } from '../useSkill';
import { dateAndTime } from '../when';
import { ChoiceControl } from './ChoiceControl';
import { Confirm } from './Confirm';
import { DetailLoading } from './RulesLoading';
import { SeverityBadge } from './SeverityBadge';
import { ShowMore } from './ShowMore';
import { SkillFindings } from './SkillFindings';

const order = Object.keys(severities);
const changes = { added: 'Added', changed: 'Changed', removed: 'Removed' } as const;

function stateText({ state, approvedAt, uncheckedReason, changes: files }: Skill, isBlocked: boolean) {
  const date = approvedAt === null ? '' : ` on ${dateAndTime(approvedAt)}`;
  const blocked = isBlocked ? ' It stays blocked until you do.' : '';
  switch (state) {
    case 'new':
      return `You haven’t approved this skill yet.${blocked}`;
    case 'changed':
      return `${
        files.length > 0
          ? `This skill changed after you approved it${date}.`
          : `Something new was found since you approved it${date}. Its files haven’t changed.`
      }${isBlocked ? ' It is blocked until you approve it again.' : ''}`;
    case 'approved':
      return `You approved this skill${date}. Its files haven’t changed since then.`;
    case 'unchecked':
      return `Ares AI can’t check this skill. ${uncheckedReason ?? ''}`.trim();
  }
}

// Each finding once, the worst first.
function foundRows({ findings }: Skill) {
  const rows = new Map<string, FoundRow>();
  for (const { rule, severity } of findings) {
    rows.set(`${severity} ${rule}`, { severity, text: visible(ruleText(rule).title) });
  }
  return [...rows.values()];
}

interface Props {
  summary: SkillSummary;
  list: Skills;
  isChecking: boolean;
  ares: Ares;
}

function Actions({ skill, ares, seen }: { skill: Skill; ares: Ares; seen: () => void }) {
  const { id, checksum, state, canTurnOff, turnedOff, source } = skill;
  const name = visible(skill.name);
  const rows = foundRows(skill);
  const canApprove = checksum !== null && (state === 'new' || state === 'changed');
  // The button that was used changes or goes away, so focus moves to the heading.
  const thenFocusHeading = async (action: Promise<boolean>) => {
    if (!(await action)) return;
    seen();
    focusHeading();
  };

  return (
    <>
      <div className="skill-actions">
        {canApprove && (
          <Confirm
            label="Approve"
            title={`Approve ${name}?`}
            lines={[
              rows.length > 0
                ? 'You accept it as it is now, with these findings:'
                : 'You accept it as it is now. Nothing was found, but this doesn’t prove that it is harmless.',
            ]}
            rows={rows}
            notes={['It starts without a warning until one of its files changes.']}
            confirm="Approve"
            onConfirm={() => void thenFocusHeading(ares.approve([{ id, checksum }]))}
          />
        )}
        {canTurnOff && (
          <Confirm
            label={turnedOff ? 'Turn on' : 'Turn off'}
            title={`Turn ${turnedOff ? 'on' : 'off'} ${name}?`}
            lines={[
              turnedOff
                ? `${ai.model} learns about it again in new sessions.`
                : `${ai.model} no longer learns about it in new sessions. Open sessions may still know the skill.`,
            ]}
            notes={[
              `This applies to every skill named ${name}, except skills from plugins. Ares AI changes your ${ai.app} settings, not the skill.`,
            ]}
            confirm={turnedOff ? 'Turn on' : 'Turn off'}
            onConfirm={() => void thenFocusHeading(ares.turnOffSkill(id, !turnedOff))}
          />
        )}
      </div>
      {!canTurnOff && source.kind === 'plugin' && (
        <p className="muted small action-note">
          To turn this skill off, turn off its plugin. Type /plugin in {ai.app}.
        </p>
      )}
    </>
  );
}

function Details({ skill, ares }: { skill: Skill; ares: Ares }) {
  const { folder, domains, source, name } = skill;
  const policy = ares.policy.value;
  const entry = policy && entryFor(policy, { kind: 'skill', name });

  return (
    <>
      <SkillFindings skill={skill} />
      {skill.changes.length > 0 && (
        <section className="detail-section">
          <h3>Files that changed</h3>
          <ShowMore items={skill.changes} className="facts" label="Files that changed">
            {({ path, change }) => (
              <li key={path}>
                <span className="fact-name">{changes[change]}</span>
                <code dir="ltr">{visible(path)}</code>
              </li>
            )}
          </ShowMore>
        </section>
      )}
      <dl className="facts">
        <div>
          <dt>Source</dt>
          <dd>
            <bdi>{sourceTitle(source)}</bdi>
          </dd>
        </div>
        <div>
          <dt>Folder</dt>
          <dd>
            <code dir="ltr">{visible(shortPath(folder))}</code>
          </dd>
        </div>
        {domains.length > 0 && (
          <div>
            <dt>Mentions</dt>
            <dd>
              <ShowMore items={domains} label="Addresses that the skill mentions">
                {(domain) => (
                  <li key={domain}>
                    <code dir="ltr">{visible(domain)}</code>
                  </li>
                )}
              </ShowMore>
            </dd>
          </div>
        )}
      </dl>
      {entry && (
        <ChoiceControl
          title={visible(whenClaude(entry))}
          entry={entry}
          note={policy.enabled ? undefined : 'Your rules are off, so this doesn’t count right now.'}
          onChoice={ares.choose}
        />
      )}
    </>
  );
}

export function SkillDetail({ summary, list, isChecking, ares }: Props) {
  const { value, error, isReplaced, load, seen } = useSkill(summary.id, list);
  const skill = value && {
    ...value,
    findings: value.findings.toSorted((a, b) => order.indexOf(a.severity) - order.indexOf(b.severity)),
  };
  const isOpenQuestion = needsLook(summary);

  return (
    <article className="skill-detail" aria-busy={!skill && error === undefined}>
      {isOpenQuestion && isSerious(summary) && summary.worst && (
        <div className="needs-badge">
          <SeverityBadge severity={summary.worst} />
        </div>
      )}
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        <bdi>{visible(summary.name)}</bdi>
      </h2>
      <p role="status" className="replaced">
        {isReplaced && 'This skill changed while it was open. Look at it again before you approve it.'}
      </p>
      {error !== undefined ? (
        <>
          <p className="muted lead">Can’t load this skill. {error}</p>
          <FlpButton
            className="section-action"
            onClick={() => void load().then((loaded) => loaded && focusHeading())}
          >
            Try again
          </FlpButton>
        </>
      ) : !skill ? (
        <DetailLoading />
      ) : (
        <>
          <p className="muted lead">
            {stateText(skill, isOpenQuestion && isHeld(summary, list, isChecking))}
            {skill.turnedOff && ' It is turned off.'}
          </p>
          <Actions skill={skill} ares={ares} seen={seen} />
          <Details skill={skill} ares={ares} />
        </>
      )}
    </article>
  );
}
