import { inWords, isOff, isWorking, problemOf, problemText } from './apps';
import { describeLicense, leftOutOf } from './account';
import type { Account, App, AppId, Status } from './api';
import { describeDamage, isDamaged } from './damage';
import type { Loaded } from './loaded';
import { mediumDate, shortDate } from './when';

export type ProtectionState = 'loading' | 'protected' | 'attention' | 'off';

export interface ProtectionView {
  state: ProtectionState;
  // A few words for the sidebar and the toolbar.
  label: string;
  title: string;
  text?: string;
  // A second line where there is room.
  note?: string;
  isDamaged?: boolean;
  // Checks may or may not run.
  isUnsure?: boolean;
  // The apps that need the user are listed in Activity.
  isListed?: boolean;
  // Whether there is something to turn on or off.
  hasSwitch?: boolean;
  action?: string;
  // The action leads to the AI tools, because the user has to choose.
  isChoice?: boolean;
  // The license is the reason, so the switch can't change it.
  isLocked?: boolean;
  // For the toolbar.
  shortLabel?: string;
}

export function describeProtection(
  { value: status, error }: Loaded<Status>,
  { value: apps, error: appsError }: Loaded<App[]>,
  last: AppId[],
  { value: account, error: accountError }: Loaded<Account>,
): ProtectionView {
  if (isDamaged(error)) {
    const { title, text } = describeDamage(error, 'settings');
    return { state: 'attention', label: 'Can’t read settings', title, text, isDamaged: true };
  }
  const failure = error ?? appsError ?? accountError;
  if (failure !== undefined) {
    return { state: 'attention', label: 'Unknown', title: 'Can’t tell if protection is on', text: failure };
  }
  if (!status || !apps || !account) return { state: 'loading', label: 'Checking', title: 'Checking protection' };

  if (!account.mayRun) {
    return {
      state: 'off',
      ...describeLicense(account),
      note: 'Your AI tools keep working. Your rules, approvals and history are kept.',
      hasSwitch: true,
      isLocked: true,
      shortLabel: 'Protection is off',
    };
  }

  const found = apps.filter((app) => app.found);
  const [only] = found;
  if (!only) {
    return {
      state: 'attention',
      label: 'No AI tools',
      title: 'No AI tools found',
      text: `Ares AI works with ${inWords(apps.map(({ name }) => name))}. Install one, run it once, and come back here.`,
    };
  }
  if (found.every(({ hooksManaged }) => hooksManaged)) {
    return {
      state: 'off',
      label: 'Not allowed',
      title: `Your company doesn’t allow checks in ${inWords(found.map(({ name }) => name))}`,
      text: 'Your AI tools work without checks.',
      note: 'Your rules and history are kept.',
    };
  }
  if (found.every(isOff)) {
    const off = { state: 'off', label: 'Off', title: 'Protection is off', hasSwitch: true } as const;
    return found.some(({ id }) => last.includes(id))
      ? {
          ...off,
          text: 'Your AI tools work without checks. Your rules and history are kept.',
          action: 'Turn on',
        }
      : {
          ...off,
          text: 'No AI tool is chosen for protection. Nothing is checked.',
          note: 'Your rules, approvals and history are kept.',
          action: 'Choose what to protect',
          isChoice: true,
        };
  }
  if (isOnlyRepair(apps)) {
    return {
      state: 'attention',
      label: 'Needs repair',
      title: 'Protection needs repair',
      text: `Some or all checks aren’t running in ${inWords(found.filter((app) => !isOff(app)).map(({ name }) => name))}.`,
      isUnsure: true,
      hasSwitch: true,
      action: 'Repair',
    };
  }

  const working = found.filter(isWorking).length;
  // It concerns all apps, so it comes before a problem with one of them.
  if (account.connectBefore !== null && working > 0) {
    const label = `On until ${mediumDate(account.connectBefore)}`;
    return {
      state: 'attention',
      label,
      shortLabel: `On until ${shortDate(account.connectBefore)}`,
      title: `Protection is ${label.replace('On', 'on')}`,
      isListed: true,
      hasSwitch: true,
    };
  }
  const some = `On for ${working} of ${found.length} tools`;
  const troubled = found.find((app) => problemOf(app) !== undefined);
  const problem = troubled && problemOf(troubled);
  if (troubled && problem) {
    const { badge, title, text } = problemText(troubled, problem);
    return {
      state: 'attention',
      label: working > 0 ? some : badge,
      title: working > 0 ? `Protection is ${some.toLowerCase()}` : title,
      text,
      isListed: true,
      hasSwitch: true,
    };
  }
  if (working === found.length && leftOutOf(account).length > 0) {
    const label = 'On, with limits';
    return { state: 'protected', label, title: 'Protection is on, with limits', hasSwitch: true };
  }
  return working === found.length
    ? { state: 'protected', label: 'On', title: 'Protection is on', hasSwitch: true }
    : { state: 'protected', label: some, title: `Protection is ${some.toLowerCase()}`, hasSwitch: true };
}

// No app is protected any more, and repair is all that helps. The overview itself says so then,
// and Activity doesn't list the apps.
export function isOnlyRepair(apps: App[]) {
  const wanted = apps.filter((app) => app.found && !isOff(app));
  return wanted.length > 0 && wanted.every((app) => problemOf(app) === 'repair');
}
