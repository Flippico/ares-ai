import { inWords, isOff, isWorking, problemOf, problemText } from './apps';
import type { App, Status } from './api';
import { describeDamage, isDamaged } from './damage';
import type { Loaded } from './loaded';

export type ProtectionState = 'loading' | 'protected' | 'attention' | 'off';

export interface ProtectionView {
  state: ProtectionState;
  // A few words for the sidebar and the toolbar.
  label: string;
  title: string;
  text?: string;
  isDamaged?: boolean;
  // Checks may or may not run.
  isUnsure?: boolean;
  // The apps that need the user are listed in Activity.
  isListed?: boolean;
  // Whether there is something to turn on or off.
  hasSwitch?: boolean;
  action?: string;
}

export function describeProtection(
  { value: status, error }: Loaded<Status>,
  { value: apps, error: appsError }: Loaded<App[]>,
): ProtectionView {
  if (isDamaged(error)) {
    const { title, text } = describeDamage(error, 'settings');
    return { state: 'attention', label: 'Can’t read settings', title, text, isDamaged: true };
  }
  const failure = error ?? appsError;
  if (failure !== undefined) {
    return { state: 'attention', label: 'Unknown', title: 'Can’t tell if protection is on', text: failure };
  }
  if (!status || !apps) return { state: 'loading', label: 'Checking', title: 'Checking protection' };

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
  if (found.every(isOff)) {
    return {
      state: 'off',
      label: 'Off',
      title: 'Protection is off',
      text: 'Your AI tools work without checks. Your rules and history are kept.',
      hasSwitch: true,
      action: 'Turn on',
    };
  }
  if (isSingleRepair(apps)) {
    return {
      state: 'attention',
      label: 'Needs repair',
      title: 'Protection needs repair',
      text: `Some or all checks aren’t running in ${only.name}.`,
      isUnsure: true,
      hasSwitch: true,
      action: 'Repair',
    };
  }

  const working = found.filter(isWorking).length;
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
  return working === found.length
    ? { state: 'protected', label: 'On', title: 'Protection is on', hasSwitch: true }
    : { state: 'protected', label: some, title: `Protection is ${some.toLowerCase()}`, hasSwitch: true };
}

// With one app the overview itself says so, and Activity doesn't list it.
export function isSingleRepair(apps: App[]) {
  const found = apps.filter((app) => app.found);
  return found.length === 1 && found.every((app) => problemOf(app) === 'repair');
}
