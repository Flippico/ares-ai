import { FlpButton } from '@flippico/design-system/button';
import { useState } from 'react';

import { hasAccount } from '../account';
import { count } from '../skills';
import type { Ares } from '../useAres';
import { Notice } from './Notice';

const KEY = 'ares.approvals-stay-here';

// An approval stays on this Mac until the user has it counted. Says so where skills are approved.
export function CountApprovals({ ares }: { ares: Ares }) {
  const [isDismissed, setIsDismissed] = useState(() => localStorage.getItem(KEY) !== null);
  const value = ares.skills.value;
  const approved = value?.skills.filter(({ state }) => state === 'approved').length ?? 0;
  if (isDismissed || approved === 0 || value?.shares !== false || !hasAccount(ares.account.value)) return null;
  return (
    <Notice
      isInfo
      title="Your approvals stay on this Mac"
      text={`You approved ${count(approved, 'skill', 'skills')}, but Ares AI doesn’t count that for anyone else. If you turn counting on, it sends only checksums, never names or text.`}
    >
      <div className="notice-actions">
        <FlpButton size="s" data-key="count-approvals" onClick={() => void ares.setShareApprovals(true)}>
          Count my approvals
        </FlpButton>
        <FlpButton
          size="s"
          onClick={() => {
            localStorage.setItem(KEY, '1');
            setIsDismissed(true);
          }}
        >
          Not now
        </FlpButton>
      </div>
    </Notice>
  );
}
