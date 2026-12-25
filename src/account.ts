import type { Abilities, Account, App, Decision, RefreshProblem } from './api';
import { mediumDate } from './when';

export const hasAccount = (account?: Account) =>
  account !== undefined && account.state !== 'unavailable';

export const mayEnterKey = ({ canEnterKey, settings }: Account) =>
  canEnterKey && settings.keyPrompt !== 'never';

export type Gate = 'sign-in' | 'waiting' | 'macs' | 'key';

// What has to be done before the app is of any use.
export function gateOf(account?: Account): Gate | undefined {
  if (!account) return undefined;
  const { state, mayRun, canSignIn, settings } = account;
  if (state === 'signing-in') return 'waiting';
  if (state === 'too-many-macs') return 'macs';
  if (mayRun) return undefined;
  if (state === 'signed-out' && canSignIn) return 'sign-in';
  return state === 'key-needed' && settings.keyPrompt === 'required' ? 'key' : undefined;
}

const labels: Record<Decision, string> = {
  allowed: 'On',
  'not-checked': 'On',
  ended: 'License ended',
  suspended: 'License suspended',
  'not-started': 'License not started',
  'too-long-offline': 'Offline too long',
  'no-license': 'No license',
  damaged: 'License damaged',
};

const since = (at?: number | null) =>
  at ? `Nothing has been checked since ${mediumDate(at)}.` : 'Nothing is checked.';

function reasonOf({ decision, license, state, settings, refreshProblem }: Account) {
  switch (decision) {
    case 'ended':
      return since(license?.endsAt);
    case 'suspended':
      return `Nothing is checked.${settings.canContactSupport ? ' Contact support to find out why.' : ''}`;
    case 'not-started':
      return license
        ? `Nothing is checked until your license starts on ${mediumDate(license.startsAt)}.`
        : 'Nothing is checked until your license starts.';
    case 'too-long-offline':
      return `${since(license?.checkAgainBefore)} Ares AI could not check your license for too long. Connect to the internet and try again.`;
    case 'damaged':
      return 'Ares AI can’t read the license saved on this Mac. Nothing is checked. Connect to the internet to load it again.';
    default:
      if (refreshProblem === 'removed') return 'This Mac was removed from the license. Nothing is checked.';
      return state === 'signed-out'
        ? 'Nobody is signed in on this Mac. Nothing is checked.'
        : 'You’re signed in, but this account has no license. Nothing is checked.';
  }
}

// Why protection is off, when the license is the reason.
export function describeLicense(account: Account) {
  const { decision, state, signInProblem } = account;
  if (state === 'signed-out' && signInProblem === 'not-in-this-version' && decision === 'no-license') {
    return {
      label: 'Off',
      title: 'Protection is off',
      text: 'Sign-in isn’t available in this version yet. Nothing is checked.',
    };
  }
  const label = labels[decision];
  const reason = label.replace(/^\w/, (first) => first.toLowerCase());
  return { label, title: `Protection is off: ${reason}`, text: reasonOf(account) };
}

export type LicenseAction = 'renew' | 'support' | 'plans' | 'connect' | 'sign-in' | 'key';

// The most useful one first.
export function licenseActions(account: Account): { id: LicenseAction; label: string }[] {
  const { decision, state, canSignIn, settings } = account;
  const { canRenew, canContactSupport, plans } = settings;
  const renew = canRenew ? [{ id: 'renew' as const, label: 'Renew license' }] : [];
  const support = canContactSupport ? [{ id: 'support' as const, label: 'Contact support' }] : [];
  const key = mayEnterKey(account) ? [{ id: 'key' as const, label: 'Enter a license key' }] : [];
  const signIn = state === 'signed-out' && canSignIn ? [{ id: 'sign-in' as const, label: 'Sign in' }] : [];
  switch (decision) {
    case 'ended':
      return [...renew, ...key];
    // Another key can't replace a suspended license.
    case 'suspended':
      return support;
    case 'not-started':
      return key;
    case 'too-long-offline':
      return [{ id: 'connect', label: 'Try again' }];
    case 'damaged':
      return [{ id: 'connect', label: 'Load license again' }, ...key];
    case 'no-license': {
      const offer = canRenew ? [{ id: plans.length > 0 ? ('plans' as const) : ('renew' as const), label: 'See plans' }] : [];
      return state === 'signed-out' ? signIn : [...offer, ...key];
    }
    default:
      return [];
  }
}

export const problemTexts: Record<RefreshProblem, string> = {
  offline: 'Couldn’t connect. Check your internet connection and try again.',
  server: 'The server of Ares AI had a problem. Try again later.',
  removed: 'This Mac was removed from the license.',
  invalid: 'Ares AI got a license that it can’t use. Try again later.',
  'this-mac': 'Ares AI couldn’t use the Keychain or its data folder on this Mac.',
};

export type Feature = 'prompt_check' | 'prompt_blocking' | 'masking' | 'skill_scanner' | 'permits';

const isKnownFeature = (name: string): name is Feature => name in featureTexts;
const featureTexts: Record<Feature, string> = {
  prompt_check: 'Checks your prompts',
  prompt_blocking: 'Blocks prompts with sensitive data',
  masking: 'Hides keys and passwords',
  skill_scanner: 'Checks your skills',
  permits: 'Follows your rules',
};
// Only what this version of the app has.
export const featuresInWords = (names: string[]) =>
  names.filter(isKnownFeature).map((name) => featureTexts[name]);

// Whether the license leaves something out that the app has.
export const isLeftOut = (account: Account | undefined, feature: Feature) =>
  account?.decision === 'allowed' && account.license !== null && !account.license.features.includes(feature);

const abilitiesOf: Record<Feature, (keyof Abilities)[]> = {
  prompt_check: ['checkPrompts'],
  prompt_blocking: [],
  masking: ['hideOutput', 'hideFailedOutput'],
  skill_scanner: ['checkSkills'],
  permits: ['followRules'],
};

// The apps as the license lets them be checked, so that no page claims more.
export function withLicense(apps: App[], account?: Account): App[] {
  if (!account || account.decision === 'not-checked') return apps;
  if (!account.mayRun) return apps.map((app) => ({ ...app, isPaused: true }));
  const features = Object.keys(featureTexts).filter(isKnownFeature);
  const leftOut = features.filter((name) => isLeftOut(account, name)).flatMap((name) => abilitiesOf[name]);
  if (leftOut.length === 0) return apps;
  const no: Partial<Abilities> = {};
  for (const name of leftOut) no[name] = 'no';
  return apps.map((app) => ({ ...app, leftOut, can: { ...app.can, ...no } }));
}
