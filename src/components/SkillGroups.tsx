import { FlpCard } from '@flippico/design-system/card';
import { FlpPopconfirm } from '@flippico/design-system/popconfirm';
import { memo, useId, useRef, useState } from 'react';

import type { Approval, SkillSummary } from '../api';
import { approvalsFor, count, needsLook, skillLabels, visible } from '../skills';
import type { SkillGroup } from '../skills';
import { ShowMore } from './ShowMore';

export const APPROVING =
  'You accept a skill as it is now, with everything that was found in it. It then starts without a warning until one of its files changes.';
export const RECORD = 'Another program on this Mac could change the record of what you approved.';

// What an approval of many skills doesn't cover.
export function LeftOut({ skills }: { skills: SkillSummary[] }) {
  const looks = skills.filter(needsLook);
  const changed = looks.filter(({ state }) => state === 'changed').length;
  const serious = looks.length - changed;
  return (
    <>
      {changed > 0 && (
        <p>
          {count(changed, 'changed skill is', 'changed skills are')} left out. Open{' '}
          {changed === 1 ? 'it' : 'them'} to see what changed.
        </p>
      )}
      {serious > 0 && (
        <p>
          {count(serious, 'skill', 'skills')} with critical or high findings{' '}
          {serious === 1 ? 'is' : 'are'} left out. Open {serious === 1 ? 'it' : 'them'} to decide.
        </p>
      )}
    </>
  );
}

const Row = memo(function Row({
  skill,
  onOpen,
}: {
  skill: SkillSummary;
  onOpen: (id: string) => void;
}) {
  const { tag, detail } = skillLabels(skill);
  return (
    <li>
      <button type="button" className="skill" data-skill={skill.id} onClick={() => onOpen(skill.id)}>
        <span className="grow">
          <bdi>{visible(skill.name)}</bdi>
          {detail && <span className="muted"> {detail}</span>}
        </span>
        <span className="tag" data-tone={tag.tone}>
          {tag.label}
        </span>
      </button>
    </li>
  );
});

interface GroupProps {
  group: SkillGroup;
  // While a name is searched, groups are open and can't be approved as a whole.
  searching: boolean;
  onOpen: (id: string) => void;
  onApprove: (items: Approval[]) => Promise<boolean>;
}

function Group({ group, searching, onOpen, onApprove }: GroupProps) {
  const { title, skills, looks, onlyNew } = group;
  const [choice, setChoice] = useState<boolean>();
  const [hadLooks, setHadLooks] = useState(looks > 0);
  const toggle = useRef<HTMLButtonElement>(null);
  const content = useId();
  if (looks > 0 && !hadLooks) setHadLooks(true);

  const open = searching || (choice ?? hadLooks);
  const approvals = searching ? [] : approvalsFor(skills);
  const amount = count(approvals.length, 'skill', 'skills');

  const approve = async () => {
    if (await onApprove(approvals)) toggle.current?.focus();
  };

  return (
    <FlpCard>
      <div className="group-head">
        <h3 className="grow">
          <button
            type="button"
            className="toggle"
            ref={toggle}
            aria-expanded={open}
            aria-controls={content}
            aria-disabled={searching}
            onClick={() => {
              if (!searching) setChoice(!open);
            }}
          >
            <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
              <path d="m6 4 4 4-4 4" fill="none" stroke="currentColor" strokeWidth="1.5" />
            </svg>
            <span>
              <bdi>{title}</bdi>{' '}
              <span className="muted">
                {count(skills.length, 'skill', 'skills')}
                {looks > 0 && `, ${count(looks, 'needs a look', 'need a look')}`}
                {onlyNew > 0 && `, ${count(onlyNew, 'new', 'new')}`}
              </span>
            </span>
          </button>
        </h3>
        {approvals.length > 0 && (
          <FlpPopconfirm
            size="s"
            label={
              approvals.length === skills.length ? `Approve all ${skills.length}` : `Approve ${amount}`
            }
            question={`Approve ${amount}?`}
            confirm="Approve"
            onFlpAction={(event) => {
              if (event.detail.confirmed === true) void approve();
            }}
          >
            <div className="confirm">
              <p>{APPROVING}</p>
              <LeftOut skills={skills} />
              <p className="muted">{RECORD}</p>
            </div>
          </FlpPopconfirm>
        )}
      </div>
      <div id={content} hidden={!open}>
        {open && (
          <ShowMore items={skills} className="skills" label={title}>
            {(skill) => <Row key={skill.id} skill={skill} onOpen={onOpen} />}
          </ShowMore>
        )}
      </div>
    </FlpCard>
  );
}

interface Props extends Omit<GroupProps, 'group'> {
  groups: SkillGroup[];
}

export const SkillGroups = memo(function SkillGroups({ groups, ...rest }: Props) {
  return groups.map((group) => <Group key={group.key} group={group} {...rest} />);
});
