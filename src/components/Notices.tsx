import { FlpButton } from '@flippico/design-system/button';

import { isDamaged } from '../damage';
import type { Nav, Page } from '../nav';
import { describeProtection } from '../protection';
import type { Ares } from '../useAres';
import { Notice } from './Notice';

interface Missing {
  text: string;
  detail?: string;
  opens?: Page;
  retry?: () => Promise<boolean>;
  retryLabel?: string;
}

function noticesOf({ status, alerts, policy, skills, ...ares }: Ares): Missing[] {
  // Damaged settings make every load fail, and one reset repairs them all.
  if (isDamaged(status.error)) return [{ text: 'Your settings are damaged', opens: 'settings' }];
  const notices: Missing[] = [];
  const { state, title, text, action } = describeProtection(status);
  if (status.value && state === 'attention') {
    const repair = action?.on === true ? () => ares.protect(true) : undefined;
    notices.push({ text: title, detail: text, retry: repair, retryLabel: action?.label });
  }
  const add = (error: string | undefined, text: string, retry: () => Promise<boolean>, page?: Page) => {
    if (error === undefined) return;
    if (isDamaged(error) && page) notices.push({ text, detail: 'They are damaged.', opens: page });
    else notices.push({ text, detail: error, retry });
  };
  add(status.error, 'Can’t tell if protection is on', ares.retryStatus);
  add(alerts.error, 'Can’t load your alerts', ares.retryStatus);
  add(policy.error, 'Can’t load your rules', ares.retryPolicy, 'commands');
  add(skills.error, 'Can’t load your skills', ares.retrySkills, 'skills');
  return notices;
}

// What is missing from the list, so that an incomplete list is never taken for a quiet one.
export function Notices({ ares, nav }: { ares: Ares; nav: Nav }) {
  const notices = noticesOf(ares);
  return (
    <div role="status">
      {notices.map(({ text, detail, opens, retry, retryLabel = 'Try again' }) => (
        <Notice key={text} title={text} text={detail}>
          {opens && (
            <FlpButton size="s" data-key={`notice:${opens}`} onClick={() => nav.open({ page: opens })}>
              Details
            </FlpButton>
          )}
          {retry && (
            <FlpButton size="s" onClick={() => void retry()}>
              {retryLabel}
            </FlpButton>
          )}
        </Notice>
      ))}
    </div>
  );
}
