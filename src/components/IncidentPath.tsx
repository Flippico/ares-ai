import type { ReactNode } from 'react';

import type { Item } from '../activity';
import { sourceName, whatWasFound } from '../alertText';
import type { Alert } from '../api';
import { namesOf } from '../apps';
import { isUnchecked } from '../describe';
import { visible } from '../skills';
import { onlyWarns } from '../stage';
import type { Ares } from '../useAres';
import { AppLogo } from './AppLogo';
import { Icon, Mark } from './Icon';

// What became of it at Ares AI. 'waits': a skill that nobody has approved yet.
type Outcome = 'passed' | 'hidden' | 'stopped' | 'waits';

const kinds = {
  prompt: { title: 'Your prompt', sign: 'Aa' },
  file: { title: 'File', sign: '{ }' },
  command: { title: 'Command', sign: '>_' },
  tool: { title: 'Action', sign: 'ƒx' },
  skill: { title: 'Skill', sign: 'Sk' },
  message: { title: 'Message', sign: '“ ”' },
} as const satisfies Record<Alert['source']['kind'], { title: string; sign: string }>;

const outcomes: Record<Alert['action'], Outcome> = {
  exposed: 'passed',
  warned: 'passed',
  'skill-warned': 'passed',
  masked: 'hidden',
  blocked: 'stopped',
  denied: 'stopped',
  'skill-blocked': 'stopped',
  asked: 'waits',
};

const verdicts: Record<Outcome, string> = {
  passed: onlyWarns ? 'Warned you' : 'Let through',
  hidden: 'Hidden',
  stopped: 'Stopped',
  waits: 'Not approved',
};

interface Path {
  outcome: Outcome;
  verdict: string;
  from: { title: string; name: string; sign: string };
  carried: string;
}

function pathOf({ alert, skill, title }: Item): Path | undefined {
  if (alert) {
    const { source, action, findings } = alert;
    const outcome = outcomes[action];
    const wasUnchecked = isUnchecked(alert);
    return {
      outcome,
      verdict: wasUnchecked ? 'Not checked' : action === 'asked' ? 'Asked you' : verdicts[outcome],
      from: { ...kinds[source.kind], name: source.kind === 'prompt' ? '' : visible(sourceName(source)) },
      carried: wasUnchecked
        ? 'not readable'
        : findings.length > 0
          ? whatWasFound(findings)
          : kinds[source.kind].title.toLowerCase(),
    };
  }
  if (!skill) return undefined;
  const isBlocked = title.endsWith('is blocked');
  return {
    outcome: isBlocked ? 'stopped' : 'waits',
    verdict: isBlocked ? 'Blocked' : verdicts.waits,
    from: { ...kinds.skill, name: visible(skill.name) },
    carried: skill.worst ? `${skill.worst} finding` : skill.state === 'changed' ? 'files changed' : 'not checked',
  };
}

function Stop({ className, sign, title, name }: { className: string; sign: ReactNode; title: string; name: string }) {
  return (
    <div className={`path-stop ${className}`}>
      <span className="path-sign">{sign}</span>
      <strong>{title}</strong>
      <span className="muted small path-name">{name}</span>
    </div>
  );
}

// The way from the source to the AI tool. The title and the text above say the same in words.
export function IncidentPath({ item, ares }: { item: Item; ares: Ares }) {
  const path = pathOf(item);
  if (!path) return null;
  const { outcome, verdict, from, carried } = path;
  const to = item.alert?.app ?? item.skill?.source.apps[0];
  const others = item.skill ? item.skill.source.apps.length - 1 : 0;
  const icon = outcome === 'hidden' ? 'lock' : outcome === 'stopped' ? 'cross' : 'warning-outline';
  return (
    <div className="path" data-outcome={outcome} aria-hidden="true">
      <div className="path-lane">
        <span className="path-carrier">
          <span className="path-value">
            <span className="path-before">{carried}</span>
            {outcome === 'hidden' && <span className="path-after">placeholder</span>}
          </span>
        </span>
      </div>
      <div className="path-stops">
        <span className="path-wire" />
        <span className="path-wire path-wire-end" />
        <Stop className="path-from" sign={from.sign} title={from.title} name={from.name} />
        <div className="path-stop path-ares">
          <span className="path-sign">
            <Mark size={26} />
          </span>
          <strong>Ares AI</strong>
          <span className="small path-verdict">
            <Icon name={icon} size={11} />
            {verdict}
          </span>
        </div>
        <Stop
          className="path-to"
          sign={to ? <AppLogo id={to} size={26} /> : '?'}
          title={to ? namesOf(ares.apps.value)(to) : 'AI tool'}
          name={others > 0 ? `and ${others} more` : ''}
        />
      </div>
    </div>
  );
}
