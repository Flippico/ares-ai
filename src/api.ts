import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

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
  action: 'warned' | 'blocked' | 'masked' | 'exposed' | 'denied';
  source: Source;
  // Empty on a denied alert, and on an exposed one when the output was too large to check.
  findings: Finding[];
}

export interface Source {
  kind: 'prompt' | 'file' | 'command' | 'tool' | 'skill';
  name: string;
}

export interface Status {
  protection: 'on' | 'off' | 'broken';
  blocking: boolean;
  masking: boolean;
  claudeFound: boolean;
  hooksDisabled: boolean;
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
}

export interface Policy {
  enabled: boolean;
  rules: Rule[];
  seen: Seen[];
}

export const getStatus = () => invoke<Status>('get_status');
export const setProtection = (on: boolean) => invoke<Status>('set_protection', { on });
export const setBlocking = (on: boolean) => invoke<Status>('set_blocking', { on });
export const setMasking = (on: boolean) => invoke<Status>('set_masking', { on });
export const getPolicy = () => invoke<Policy>('get_policy');
export const setPolicyEnabled = (on: boolean) => invoke<Policy>('set_policy_enabled', { on });
export const setChoice = (target: Target, choice: Choice) =>
  invoke<Policy>('set_choice', { target, choice });
export const resetDamaged = () => invoke<void>('reset_damaged');
export const listAlerts = () => invoke<Alert[]>('list_alerts');
export const clearAlerts = () => invoke<void>('clear_alerts');
export const checkText = (text: string) => invoke<Finding[]>('check_text', { text });
export const onAlert = (handler: (alert: Alert) => void) =>
  listen<Alert>('alert', (event) => handler(event.payload));
