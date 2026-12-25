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
  action: 'warned' | 'blocked' | 'masked' | 'exposed';
  source: Source;
  // Empty on an exposed alert when the output was too large to check.
  findings: Finding[];
}

export interface Source {
  kind: 'prompt' | 'file' | 'command' | 'tool';
  name: string;
}

export interface Status {
  protection: 'on' | 'off' | 'broken';
  blocking: boolean;
  masking: boolean;
  claudeFound: boolean;
  hooksDisabled: boolean;
}

export const getStatus = () => invoke<Status>('get_status');
export const setProtection = (on: boolean) => invoke<Status>('set_protection', { on });
export const setBlocking = (on: boolean) => invoke<Status>('set_blocking', { on });
export const setMasking = (on: boolean) => invoke<Status>('set_masking', { on });
export const listAlerts = () => invoke<Alert[]>('list_alerts');
export const clearAlerts = () => invoke<void>('clear_alerts');
export const checkText = (text: string) => invoke<Finding[]>('check_text', { text });
export const onAlert = (handler: (alert: Alert) => void) =>
  listen<Alert>('alert', (event) => handler(event.payload));
