import { FlpButton } from '@flippico/design-system/button';

import { isDamaged } from '../damage';
import type { Nav, Page } from '../nav';
import type { Ares } from '../useAres';

interface Notice {
  text: string;
  detail?: string;
  opens?: Page;
  retry?: () => Promise<boolean>;
}

function noticesOf({ status, alerts, policy, skills, ...ares }: Ares): Notice[] {
  // Damaged settings make every load fail, and one reset repairs them all.
  if (isDamaged(status.error)) return [{ text: 'Your settings are damaged.', opens: 'settings' }];
  const notices: Notice[] = [];
  const add = (error: string | undefined, text: string, retry: () => Promise<boolean>, page?: Page) => {
    if (error === undefined) return;
    if (isDamaged(error) && page) notices.push({ text: `${text} They are damaged.`, opens: page });
    else notices.push({ text, detail: error, retry });
  };
  add(status.error, 'Can’t tell if protection is on.', ares.retryStatus);
  add(alerts.error, 'Can’t load your alerts.', ares.retryStatus);
  add(policy.error, 'Can’t load your rules.', ares.retryPolicy, 'commands');
  add(skills.error, 'Can’t load your skills.', ares.retrySkills, 'skills');
  return notices;
}

// What is missing from the list, so that an incomplete list is never taken for a quiet one.
export function Notices({ ares, nav }: { ares: Ares; nav: Nav }) {
  const notices = noticesOf(ares);
  return (
    <div role="status">
      {notices.map(({ text, detail, opens, retry }) => (
        <div className="notice-card" key={text}>
          <p className="grow">
            <strong>{text}</strong> {detail && <span className="muted">{detail}</span>}
          </p>
          {opens && (
            <FlpButton size="s" data-key={`notice:${opens}`} onClick={() => nav.open({ page: opens })}>
              Details
            </FlpButton>
          )}
          {retry && (
            <FlpButton size="s" onClick={() => void retry()}>
              Try again
            </FlpButton>
          )}
        </div>
      ))}
    </div>
  );
}
