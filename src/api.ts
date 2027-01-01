import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import { visible } from './skills';

export type AppId = 'claude' | 'codex' | 'kimi' | 'gemini' | 'opencode' | 'copilot';
export type Product = 'cli' | 'vscode';
export type Ability = 'yes' | 'partly' | 'no';

export interface Abilities {
  checkPrompts: Ability;
  followRules: Ability;
  // With 'no', a call that should ask is blocked.
  ask: Ability;
  hideOutput: Ability;
  hideFailedOutput: Ability;
  subagents: Ability;
  // With 'no', the skills are only scanned.
  checkSkills: Ability;
  // Messages from one agent to another.
  checkMessages: Ability;
}

// An AI tool. In the data a "tool" is something that such an app calls.
export interface App {
  id: AppId;
  name: string;
  found: boolean;
  // 'needs-approval': the user still has to approve the checks in the app.
  // 'too-old': it was on, but Ares AI doesn't support this version.
  protection: 'on' | 'off' | 'broken' | 'needs-approval' | 'too-old';
  hooksDisabled: boolean;
  // A company allows only its own hooks, so the user can't change it.
  hooksManaged: boolean;
  // For Copilot. VS Code has it built in, which doesn't say that it is used there.
  products: Product[];
  // Its settings can't be read, or the last change failed.
  error: string | null;
  errorKind: 'damaged' | 'comments' | 'too-old' | 'other' | null;
  can: Abilities;
  // Codes such as 'trusted-folders-only'.
  limits: string[];
  settingsFile: string;
  lastUsed: number | null;
  version: string | null;
  // Both are about Copilot CLI in Copilot.
  oldestVersion: string | null;
  // Set by the interface: the license doesn't allow checks now.
  isPaused?: boolean;
  // Set by the interface: what the plan leaves out.
  leftOut?: (keyof Abilities)[];
}

export type Severity = 'critical' | 'high' | 'medium' | 'low';

export interface Finding {
  kind: string;
  label: string;
  severity: Severity;
  preview: string;
}

export interface Alert {
  id: string;
  at: number;
  project: string;
  sessionId: string;
  app: AppId;
  action:
    | 'warned'
    | 'blocked'
    | 'masked'
    | 'exposed'
    | 'denied'
    | 'skill-blocked'
    | 'skill-warned'
    // The AI tool waited for the user's answer.
    | 'asked';
  source: Source;
  // Empty on a denied or skill alert, and on an exposed one when the output was too large to check.
  findings: Finding[];
  // What the AI got instead, one for each finding. Only when values were replaced.
  placeholders?: string[];
  // 'new', 'changed', 'new-finding', 'unchecked' or the name of a rule.
  skillReason?: string | null;
  // Only when the source is a message between agents.
  message?: Message;
  // The user has dealt with it.
  done: boolean;
}

// A value that was found, with the rest of its line.
export interface Revealed {
  label: string;
  before: string;
  value: string;
  after: string;
  // What the AI got instead of the value.
  placeholder?: string;
}

// A conversation of an AI tool, as the tool stores it on this Mac.
export interface Session {
  app: AppId;
  id: string;
  // The ID that the alerts have.
  sessionId: string;
  // 'recent': closed, or the tool doesn't say whether it is still open.
  state: 'working' | 'waiting' | 'open' | 'recent';
  title: string | null;
  folder: string | null;
  provider: string;
  model: string | null;
  // How much the last request sent, with the whole conversation so far.
  tokens: number | null;
  last: number;
}

export interface Sessions {
  sessions: Session[];
  // The apps whose sessions Ares AI can't read.
  unread: AppId[];
}

// The connections of one session, or of one program, to one provider.
export interface TrafficLine {
  app: AppId;
  // Null for an address of no provider that Ares AI knows.
  provider: string | null;
  // Only for Claude Code.
  session: string | null;
  connections: number;
  // In bytes, since the last look.
  sent: number;
  received: number;
}

export interface TrafficNow {
  // Null for the first look, which has nothing to compare with.
  millis: number | null;
  lines: TrafficLine[];
  isStarting: boolean;
}

export interface SentItem {
  id: string;
  at: number;
  kind: 'prompt' | 'file' | 'command' | 'tool' | 'skill' | 'added';
  name: string;
  tool: string;
  // It went to an agent that helps the main one.
  helper: boolean;
  bytes: number;
  images: number;
  // The kinds of sensitive data that the provider has received in it.
  found: string[];
  // How many values Ares AI has hidden in it.
  hidden: number;
  // False when it is too large to look for sensitive data.
  isChecked: boolean;
}

export interface Sent {
  // The newest first.
  items: SentItem[];
  isPart: boolean;
}

// A piece with a label stands for a value that isn't shown.
export interface SentText {
  pieces: { text: string; label?: string }[];
  isCut: boolean;
}

export interface Message {
  // 'answered': the result of an agent that the caller waited for.
  step: 'sent' | 'answered' | 'arrived';
  // Null for the main agent, or when the name isn't known.
  from: string | null;
  to: string | null;
  // 'secret', 'personal-data', 'unreadable' or a rule such as 'hidden-text'.
  reason: string;
}

export interface Source {
  kind: 'prompt' | 'file' | 'command' | 'tool' | 'skill' | 'message';
  name: string;
}

export interface Status {
  blocking: boolean;
  masking: boolean;
  // Whether an AI gets placeholders instead of sensitive data. Otherwise Ares AI only warns.
  replaces: boolean;
  // How many public numbers, such as a NIP, are replaced because the user called them real.
  realValues: number;
  // Whether messages between agents are checked.
  messages: boolean;
}

export type Choice = 'allow' | 'ask' | 'block';

export interface Target {
  kind: 'skill' | 'command' | 'path' | 'tool' | 'server' | 'new-server';
  name: string;
}

export interface Rule {
  target: Target;
  choice: Choice;
  builtIn: boolean;
}

export interface Seen {
  target: Target;
  lastUsed: number;
  count: number;
  apps: AppId[];
}

export interface Policy {
  enabled: boolean;
  rules: Rule[];
  seen: Seen[];
}

export type SkillSeverity = 'critical' | 'high' | 'medium' | 'info';
export type SkillMode = 'warn' | 'block';

export interface SkillSource {
  kind: 'personal' | 'project' | 'plugin' | 'synced' | 'command';
  label: string;
  // The apps that load skills from this place.
  apps: AppId[];
}

// What the service of Ares AI says about exactly this version of a skill.
export interface SkillRating {
  level: 'malicious' | 'suspicious' | 'safe';
  reason: string | null;
  // No person has checked it yet.
  isFromAi: boolean;
}

export interface SkillSummary {
  id: string;
  name: string;
  source: SkillSource;
  state: 'approved' | 'new' | 'changed' | 'unchecked';
  // For 'changed': true when the files are the same and only a finding is new.
  onlyNewFindings?: boolean;
  worst: SkillSeverity | null;
  checksum: string | null;
  // Missing or null when the service doesn’t know this version.
  rating?: SkillRating | null;
  // A person at Ares AI found this version safe, and nothing critical was found.
  trusted?: boolean;
  // How many users have approved this version. Null when too few have.
  approvedBy?: number | null;
  findingCount: number;
  canTurnOff: boolean;
  turnedOff: boolean;
}

export interface SkillFinding {
  rule: string;
  severity: SkillSeverity;
  file: string;
  line: number | null;
  excerpt: string | null;
}

export interface SkillChange {
  path: string;
  change: 'added' | 'changed' | 'removed';
}

export interface SkillDetail extends SkillSummary {
  folder: string;
  approvedAt: number | null;
  uncheckedReason: string | null;
  findings: SkillFinding[];
  changes: SkillChange[];
  // Without links, the instructions first.
  files: string[];
  domains: string[];
}

export type SkillFile = { kind: 'text'; text: string } | { kind: 'too-large' | 'not-text' };

export interface Skills {
  mode: SkillMode;
  // The user's own switch.
  enabled: boolean;
  // With false, nothing is scanned or checked, whatever the switch says.
  licensed: boolean;
  scanning: boolean;
  // Only critical findings count until the list was opened once.
  quiet?: boolean;
  // Whether the user's approvals are counted for others.
  shares?: boolean;
  skills: SkillSummary[];
}

// The checksum of the version that was shown, so a later version is never approved unseen.
export interface Approval {
  id: string;
  checksum: string;
}

export type Decision =
  | 'allowed'
  | 'not-checked'
  | 'ended'
  | 'suspended'
  | 'not-started'
  | 'too-long-offline'
  | 'no-license'
  | 'damaged';

export type RefreshProblem = 'offline' | 'server' | 'removed' | 'invalid' | 'this-mac';

export interface License {
  plan: string;
  features: string[];
  // The last group of the key.
  keyHint: string | null;
  startsAt: number;
  endsAt: number | null;
  checkAgainBefore: number;
}

export interface Plan {
  name: string;
  priceText: string;
  features: string[];
  highlighted: boolean;
}

export interface Account {
  state: 'unavailable' | 'signed-out' | 'signing-in' | 'key-needed' | 'too-many-macs' | 'signed-in';
  canSignIn: boolean;
  signInProblem: 'no-service' | 'not-in-this-version' | null;
  canEnterKey: boolean;
  // When this is false, nothing is checked, whatever the apps say.
  mayRun: boolean;
  decision: Decision;
  // Only in the last days before protection stops because Ares AI couldn't connect.
  connectBefore: number | null;
  email: string | null;
  deviceName: string | null;
  license: License | null;
  macs: { number: number; name: string; lastContact: number | null }[];
  lastRefresh: number | null;
  refreshProblem: RefreshProblem | null;
  settings: {
    keyPrompt: 'never' | 'optional' | 'required';
    paywall: 'off' | 'on-locked-feature' | 'on-start-dismissible' | 'on-start-required';
    plans: Plan[];
    text: { title: string | null; description: string | null; button: string | null };
    canRenew: boolean;
    canContactSupport: boolean;
  };
}

export type KeyResult =
  | { kind: 'accepted'; account: Account }
  | { kind: 'replace-needed' | 'refused' | 'too-many' | 'sign-in-needed' };

export type SignOutResult =
  | { kind: 'signed-out' | 'signed-out-here'; account: Account }
  | { kind: 'not-reached' };

export interface Startup {
  atLogin: boolean;
  asked: boolean;
}

export const getAccount = () => invoke<Account>('get_account');
export const startSignIn = () => invoke<Account>('start_sign_in');
export const cancelSignIn = () => invoke<Account>('cancel_sign_in');
export const enterLicenseKey = (key: string, replace: boolean) =>
  invoke<KeyResult>('enter_license_key', { key, replace });
export const refreshLicense = () => invoke<Account>('refresh_license');
export const removeMac = (number: number) => invoke<Account>('remove_mac', { number });
export const setDeviceName = (name: string) => invoke<Account>('set_device_name', { name });
export const signOut = (evenOffline: boolean) => invoke<SignOutResult>('sign_out', { evenOffline });
export const copyLicenseKey = () => invoke<null>('copy_license_key');
export const openRenewPage = () => invoke<null>('open_renew_page');
export const openSupportPage = () => invoke<null>('open_support_page');
export const onAccountChanged = (handler: () => void) => listen('account-changed', () => handler());
// The menu bar opens the window to show what needs the user.
export const onShowActivity = (handler: () => void) => listen('show-activity', () => handler());
export const onShowTraffic = (handler: () => void) => listen('show-traffic', () => handler());
export const getStartup = () => invoke<Startup>('get_startup');
export const setStartup = (atLogin: boolean) => invoke<Startup>('set_startup', { atLogin });

export const listSkills = () => invoke<Skills>('list_skills');
export const openSkills = () => invoke<null>('open_skills');
export const scanSkills = () => invoke<null>('scan_skills');
export const getSkill = (id: string) => invoke<SkillDetail>('get_skill', { id });
export const readSkillFile = (id: string, path: string) =>
  invoke<SkillFile>('read_skill_file', { id, path });
export const approveSkills = (items: Approval[]) => invoke<Skills>('approve_skills', { items });
export const setSkillMode = (mode: SkillMode) => invoke<Skills>('set_skill_mode', { mode });
export const setSkillChecks = (on: boolean) => invoke<Skills>('set_skill_checks', { on });
export const setShareApprovals = (on: boolean) => invoke<Skills>('set_share_approvals', { on });
export const turnOffSkill = (id: string, off: boolean) =>
  invoke<Skills>('turn_off_skill', { id, off });
export const onSkillsChanged = (handler: () => void) => listen('skills-changed', () => handler());

export const getStatus = () => invoke<Status>('get_status');
export const listApps = () => invoke<App[]>('list_apps');
// An app that couldn't be changed has an `error` in the answer.
export const setAppProtection = (ids: AppId[], on: boolean) =>
  invoke<App[]>('set_app_protection', { ids, on });
export const showAppSettings = (id: AppId) => invoke<null>('show_app_settings', { id });
export const setBlocking = (on: boolean) => invoke<Status>('set_blocking', { on });
export const setMasking = (on: boolean) => invoke<Status>('set_masking', { on });
// How many values an AI got placeholders for, in all and in the last 24 hours.
export interface Replaced {
  total: number;
  day: number;
}

export const countReplaced = () => invoke<Replaced>('count_replaced');
// Resolves to false when a public number of the alert can't be replaced from now on.
export const setReal = (id: string, on: boolean) => invoke<boolean>('set_real', { id, on });
export const forgetRealValues = () => invoke<Status>('forget_real_values');
export const setReplaces = (on: boolean) => invoke<Status>('set_replaces', { on });
export const setMessages = (on: boolean) => invoke<Status>('set_messages', { on });
export const getPolicy = () => invoke<Policy>('get_policy');
export const setPolicyEnabled = (on: boolean) => invoke<Policy>('set_policy_enabled', { on });
export const setChoice = (target: Target, choice: Choice) =>
  invoke<Policy>('set_choice', { target, choice });
export const resetDamaged = () => invoke<void>('reset_damaged');
// The name of the project folder is only shown, so its hidden characters are made visible here.
// Older alerts name a command after the `cd` that it starts with, which says nothing.
function tidied(alert: Alert): Alert {
  const { source, action } = alert;
  const isCd = source.kind === 'command' && source.name === 'cd' && action !== 'denied';
  return { ...alert, project: visible(alert.project), source: isCd ? { ...source, name: '' } : source };
}

export const listAlerts = () => invoke<Alert[]>('list_alerts').then((alerts) => alerts.map(tidied));
export const revealValues = (id: string) => invoke<Revealed[]>('reveal_values', { id });
export const getTraffic = () => invoke<TrafficNow>('get_traffic');
export const listSessions = () => invoke<Sessions>('list_sessions');
// Null when the session hasn't sent anything yet, or its conversation is gone.
export const listSent = (app: AppId, id: string) => invoke<Sent | null>('list_sent', { app, id });
export const readSent = (app: AppId, id: string, item: string) =>
  invoke<SentText | null>('read_sent', { app, id, item });
export const clearAlerts = () => invoke<void>('clear_alerts');
export const markAlertsDone = (ids: string[]) => invoke<void>('mark_alerts_done', { ids });
// The kinds of findings that have a page where a new token can be made.
export const tokenPages = () => invoke<string[]>('token_pages');
export const openTokenPage = (kind: string) => invoke<void>('open_token_page', { kind });
export const checkText = (text: string) => invoke<Finding[]>('check_text', { text });
export const onAlert = (handler: (alert: Alert) => void) =>
  listen<Alert>('alert', (event) => handler(tidied(event.payload)));
