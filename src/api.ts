import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type AppId = 'claude' | 'codex' | 'kimi' | 'gemini' | 'opencode';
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
  // Its settings can't be read, or the last change failed.
  error: string | null;
  errorKind: 'damaged' | 'comments' | 'too-old' | 'other' | null;
  can: Abilities;
  // Codes such as 'trusted-folders-only'.
  limits: string[];
  settingsFile: string;
  lastUsed: number | null;
  version: string | null;
  oldestVersion: string | null;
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
    | 'skill-warned';
  source: Source;
  // Empty on a denied or skill alert, and on an exposed one when the output was too large to check.
  findings: Finding[];
  // 'new', 'changed', 'new-finding', 'unchecked' or the name of a rule.
  skillReason?: string | null;
  // The user has dealt with it.
  done: boolean;
}

export interface Source {
  kind: 'prompt' | 'file' | 'command' | 'tool' | 'skill';
  name: string;
}

export interface Status {
  blocking: boolean;
  masking: boolean;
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

export interface SkillSummary {
  id: string;
  name: string;
  source: SkillSource;
  state: 'approved' | 'new' | 'changed' | 'unchecked';
  // For 'changed': true when the files are the same and only a finding is new.
  onlyNewFindings?: boolean;
  worst: SkillSeverity | null;
  checksum: string | null;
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
  domains: string[];
}

export interface Skills {
  mode: SkillMode;
  enabled: boolean;
  scanning: boolean;
  // Only critical findings count until the list was opened once.
  quiet?: boolean;
  skills: SkillSummary[];
}

// The checksum of the version that was shown, so a later version is never approved unseen.
export interface Approval {
  id: string;
  checksum: string;
}

export const listSkills = () => invoke<Skills>('list_skills');
export const openSkills = () => invoke<null>('open_skills');
export const scanSkills = () => invoke<null>('scan_skills');
export const getSkill = (id: string) => invoke<SkillDetail>('get_skill', { id });
export const approveSkills = (items: Approval[]) => invoke<Skills>('approve_skills', { items });
export const setSkillMode = (mode: SkillMode) => invoke<Skills>('set_skill_mode', { mode });
export const setSkillChecks = (on: boolean) => invoke<Skills>('set_skill_checks', { on });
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
export const getPolicy = () => invoke<Policy>('get_policy');
export const setPolicyEnabled = (on: boolean) => invoke<Policy>('set_policy_enabled', { on });
export const setChoice = (target: Target, choice: Choice) =>
  invoke<Policy>('set_choice', { target, choice });
export const resetDamaged = () => invoke<void>('reset_damaged');
export const listAlerts = () => invoke<Alert[]>('list_alerts');
export const clearAlerts = () => invoke<void>('clear_alerts');
export const markAlertsDone = (ids: string[]) => invoke<void>('mark_alerts_done', { ids });
// The kinds of findings that have a page where a new token can be made.
export const tokenPages = () => invoke<string[]>('token_pages');
export const openTokenPage = (kind: string) => invoke<void>('open_token_page', { kind });
export const checkText = (text: string) => invoke<Finding[]>('check_text', { text });
export const onAlert = (handler: (alert: Alert) => void) =>
  listen<Alert>('alert', (event) => handler(event.payload));
