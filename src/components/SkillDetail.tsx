import { FlpButton } from '@flippico/design-system/button';
import { useMemo, useRef, useState } from 'react';

import { isLeftOut } from '../account';
import { whenUsed } from '../advice';
import type { SkillDetail as Skill, SkillSummary, Skills } from '../api';
import { canStop, inWords, isWorking, namesOf, ofSkill } from '../apps';
import { shortPath } from '../describe';
import { thenFocusHeading } from '../nav';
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
import { SkillReview } from './SkillReview';
import { SkillStatus } from './SkillStatus';
import type { Spot } from './SkillReview';

const order = Object.keys(severities);
const changes = { added: 'Added', changed: 'Changed', removed: 'Removed' } as const;

function stateText(skill: Skill, isBlocked: boolean, notChecked?: string) {
  const { state, approvedAt, uncheckedReason, changes: files } = skill;
  const date = approvedAt === null ? '' : ` on ${dateAndTime(approvedAt)}`;
  const blocked = isBlocked ? ' It stays blocked until you do.' : '';
  switch (state) {
    case 'new':
      if (skill.trusted) return 'Ares AI checked exactly this version and found it safe.';
      return `You haven’t approved this skill yet.${blocked}`;
    case 'changed':
      return `${
        files.length > 0
          ? `This skill changed after you approved it${date}.`
          : `Something new was found since you approved it${date}. Its files haven’t changed.`
      }${isBlocked ? ' It is blocked until you approve it again.' : ''}`;
    case 'approved':
      return `You approved this skill${date}. ${
        notChecked ?? 'Its files haven’t changed since then.'
      }`;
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
  ares: Ares;
}

interface ActionsProps {
  skill: Skill;
  ares: Ares;
  seen: () => void;
  onReview: (spot: Spot) => void;
}

function Actions({ skill, ares, seen, onReview }: ActionsProps) {
  const review = useRef<HTMLElementTagNameMap['flp-button']>(null);
  const main = skill.files[0];
  const { id, checksum, state, canTurnOff, turnedOff, source } = skill;
  const name = visible(skill.name);
  // Only Claude Code can turn off a single skill.
  const app = namesOf(ares.apps.value)('claude');
  const others = ofSkill(ares.apps.value, skill).filter((each) => each.found && each.id !== 'claude');
  const rows = foundRows(skill);
  const canApprove = checksum !== null && (state === 'new' || state === 'changed');
  const finish = (action: Promise<boolean>) =>
    thenFocusHeading(
      action.then((saved) => {
        if (saved) seen();
        return saved;
      }),
    );

  return (
    <>
      <div className="skill-actions">
        {main !== undefined && (
          <FlpButton
            ref={review}
            aria-haspopup="dialog"
            onClick={() => {
              // The dialog gives focus back to what had it when it opened.
              review.current?.focus();
              onReview({ file: main });
            }}
          >
            Review whole skill
          </FlpButton>
        )}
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
            onConfirm={() => finish(ares.approve([{ id, checksum }]))}
          />
        )}
        {canTurnOff && (
          <Confirm
            label={turnedOff ? 'Turn on' : 'Turn off'}
            title={`Turn ${turnedOff ? 'on' : 'off'} ${name}?`}
            lines={[
              turnedOff
                ? `${app} learns about it again in new sessions.`
                : `${app} no longer learns about it in new sessions. Open sessions may still know the skill.`,
            ]}
            notes={[
              `This applies to every skill named ${name}, except skills from plugins. Ares AI changes your ${app} settings, not the skill.`,
              ...(others.length > 0
                ? [`It stays as it is in ${inWords(others.map((each) => each.name))}.`]
                : []),
            ]}
            confirm={turnedOff ? 'Turn on' : 'Turn off'}
            onConfirm={() => finish(ares.turnOffSkill(id, !turnedOff))}
          />
        )}
      </div>
      {!canTurnOff && source.kind === 'plugin' && (
        <p className="muted small action-note">
          To turn this skill off, turn off its plugin. Type /plugin in {app}.
        </p>
      )}
    </>
  );
}

function Details({ skill, ares, onReview }: Omit<ActionsProps, 'seen'>) {
  const { folder, domains, source, name } = skill;
  const policy = ares.policy.value;
  const entry = policy && entryFor(policy, { kind: 'skill', name });

  return (
    <>
      <SkillStatus skill={skill} />
      <SkillFindings skill={skill} onReview={onReview} />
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
          <dt>AI tools</dt>
          <dd>{inWords(source.apps.map(namesOf(ares.apps.value)))}</dd>
        </div>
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
          title={visible(whenUsed(entry))}
          entry={entry}
          apps={ofSkill(ares.apps.value, skill)}
          note={
            ares.protection.isLocked
              ? 'Protection is off, so this doesn’t count right now.'
              : policy.enabled
                ? undefined
                : 'Your rules are off, so this doesn’t count right now.'
          }
          onChoice={ares.choose}
        />
      )}
    </>
  );
}

export function SkillDetail({ summary, list, ares }: Props) {
  const { value, error, isReplaced, load, seen } = useSkill(summary.id, list);
  const [review, setReview] = useState<Spot>();
  const skill = useMemo(
    () =>
      value && {
        ...value,
        findings: value.findings.toSorted((a, b) => order.indexOf(a.severity) - order.indexOf(b.severity)),
      },
    [value],
  );
  const isOpenQuestion = needsLook(summary);
  const notChecked = list.licensed
    ? undefined
    : isLeftOut(ares.account.value, 'skill_scanner')
      ? 'Your plan doesn’t include checking it for changes.'
      : 'Ares AI isn’t checking right now if its files change.';
  const apps = ares.apps.value;
  const isBlocked = isOpenQuestion && isHeld(summary, list, canStop(apps, list, summary));
  // Apps that load the skill, but don't say when it starts.
  const blind = ofSkill(apps, summary).filter((app) => isWorking(app) && app.can.checkSkills !== 'yes');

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
          <FlpButton className="section-action" onClick={() => thenFocusHeading(load())}>
            Try again
          </FlpButton>
        </>
      ) : !skill ? (
        <DetailLoading />
      ) : (
        <>
          <p className="muted lead">
            {stateText(skill, isBlocked, notChecked)}
            {isBlocked &&
              blind.length > 0 &&
              ` It can still start in ${inWords(blind.map(({ name }) => name))}.`}
            {skill.turnedOff && ' It is turned off.'}
          </p>
          <Actions skill={skill} ares={ares} seen={seen} onReview={setReview} />
          <Details skill={skill} ares={ares} onReview={setReview} />
          {review && <SkillReview skill={skill} start={review} onClosed={() => setReview(undefined)} />}
        </>
      )}
    </article>
  );
}
