import { FlpButton } from '@flippico/design-system/button';

import { isDamaged } from '../damage';
import { thenFocusHeading } from '../nav';
import type { Nav, Page } from '../nav';
import type { Ares } from '../useAres';
import { LicenseActions } from './LicenseActions';
import { Notice } from './Notice';

interface Missing {
  text: string;
  detail?: string;
  opens?: Page;
  openLabel?: string;
  retry?: () => Promise<boolean>;
  retryLabel?: string;
  isOff?: boolean;
  isLicense?: boolean;
}

function noticesOf({ status, apps, alerts, policy, skills, ...ares }: Ares): Missing[] {
  const notices: Missing[] = [];
  const { state, title, text, action, isListed, isChoice, isLocked } = ares.protection;
  // Apps that need the user are items of the list.
  if (status.value && apps.value && (state === 'off' || (state === 'attention' && !isListed))) {
    const retry = action ? () => ares.protectAll(true) : ares.retryApps;
    const next = isLocked ? { isLicense: true } : isChoice ? { opens: 'apps' as const, openLabel: action } : { retry, retryLabel: action };
    notices.push({ text: title, detail: text, isOff: state === 'off', ...next });
  }
  const add = (error: string | undefined, text: string, retry: () => Promise<boolean>, page?: Page) => {
    if (error === undefined) return;
    if (isDamaged(error) && page) notices.push({ text, detail: 'They are damaged.', opens: page });
    else notices.push({ text, detail: error, retry });
  };
  add(status.error, 'Can’t tell if protection is on', ares.retryStatus);
  add(apps.error, 'Can’t load your AI tools', ares.retryApps);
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
      {notices.map(({ text, detail, opens, openLabel = 'Details', retry, retryLabel = 'Try again', isOff, isLicense }) => (
        <Notice key={text} title={text} text={detail} isOff={isOff}>
          {isLicense && <LicenseActions ares={ares} nav={nav} size="s" />}
          {opens && (
            <FlpButton size="s" data-key={`notice:${opens}`} onClick={() => nav.open({ page: opens })}>
              {openLabel}
            </FlpButton>
          )}
          {retry && (
            <FlpButton size="s" onClick={() => thenFocusHeading(retry())}>
              {retryLabel}
            </FlpButton>
          )}
        </Notice>
      ))}
    </div>
  );
}
