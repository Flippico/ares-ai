import { FlpPopconfirm } from '@flippico/design-system/popconfirm';
import { useMemo, useRef } from 'react';

import type { Approval, SkillSummary } from '../api';
import { approvalsFor, count, isOnlyNew, needsLook } from '../skills';
import { LeftOut, RECORD } from './SkillGroups';

interface Props {
  skills: SkillSummary[];
  scanning: boolean;
  onApprove: (items: Approval[]) => Promise<void>;
}

export function NewSkills({ skills, scanning, onApprove }: Props) {
  const saving = useRef(false);
  const onlyNew = useMemo(() => skills.filter(isOnlyNew), [skills]);
  const approvals = useMemo(() => approvalsFor(onlyNew), [onlyNew]);
  if (onlyNew.length === 0) return null;

  const one = approvals.length === 1;
  const amount = count(approvals.length, 'skill', 'skills');
  const verb = skills.some(needsLook) ? ['more is new', 'more are new'] : ['is new', 'are new'];

  const approve = async () => {
    if (saving.current || scanning) return;
    saving.current = true;
    await onApprove(approvals);
    saving.current = false;
  };

  return (
    <div className="new-skills">
      <p className="grow muted">
        {count(onlyNew.length, verb[0] ?? '', verb[1] ?? '')}, with nothing serious found.
      </p>
      {approvals.length > 0 && (
        <FlpPopconfirm
          size="s"
          label={one ? 'Approve it' : 'Approve them'}
          question={`Approve ${amount}?`}
          confirm="Approve"
          disabled={scanning}
          onFlpAction={(event) => {
            if (event.detail.confirmed === true) void approve();
          }}
        >
          <div className="confirm">
            <p>
              You accept {one ? 'this skill as it is' : 'these skills as they are'} now, with
              everything that was found in {one ? 'it' : 'them'}. A skill then starts without a
              warning until one of its files changes.
            </p>
            <LeftOut skills={skills} />
            <p className="muted">{RECORD}</p>
          </div>
        </FlpPopconfirm>
      )}
    </div>
  );
}
