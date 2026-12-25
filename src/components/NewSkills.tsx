import { useMemo } from 'react';

import type { Approval, SkillSummary } from '../api';
import { approvalsFor, bulkApproval, count, isOnlyNew, needsLook } from '../skills';
import { Confirm } from './Confirm';

interface Props {
  skills: SkillSummary[];
  scanning: boolean;
  onApprove: (items: Approval[]) => Promise<void>;
}

export function NewSkills({ skills, scanning, onApprove }: Props) {
  const onlyNew = useMemo(() => skills.filter(isOnlyNew).length, [skills]);
  const approvals = useMemo(() => approvalsFor(skills), [skills]);
  if (onlyNew === 0) return null;

  const text = skills.some(needsLook)
    ? count(onlyNew, 'more is new', 'more are new')
    : count(onlyNew, 'is new', 'are new');

  return (
    <div className="new-skills">
      <p className="grow muted">{text}, with nothing serious found.</p>
      {approvals.length > 0 && (
        <Confirm
          {...bulkApproval(approvals.length, skills)}
          size="s"
          label={approvals.length === 1 ? 'Approve it' : 'Approve them'}
          disabled={scanning}
          onConfirm={() => void onApprove(approvals)}
        />
      )}
    </div>
  );
}
