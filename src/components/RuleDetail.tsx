import { alertKey } from '../activity';
import { whenUsed } from '../advice';
import { alertText } from '../alertText';
import { namesOf } from '../apps';
import { splitTool } from '../describe';
import type { Nav } from '../nav';
import { isAbout, timesUsed } from '../targets';
import type { Entry } from '../targets';
import type { Ares } from '../useAres';
import { longTimeInText } from '../when';
import { ChoiceControl } from './ChoiceControl';
import { Icon } from './Icon';
import { ServiceTools } from './ServiceTools';

const RECENT = 5;

function usage({ seen, target }: Entry, last: (at: number) => string) {
  // Ares AI doesn't record which paths are used.
  if (target.kind === 'path' || target.kind === 'new-server') return '';
  return seen ? `${timesUsed(seen)}, ${last(seen.lastUsed)}` : timesUsed();
}

function about(entry: Entry) {
  const { target, detail, hasRule, builtIn } = entry;
  return [
    target.kind === 'tool' && splitTool(target.name) && detail,
    usage(entry, (at) => `last ${longTimeInText(at)}`),
    builtIn && 'This rule is set by Ares AI. You can change it.',
    hasRule && !builtIn && target.kind === 'path' && 'This rule is set by you.',
  ]
    .filter(Boolean)
    .join('. ');
}

interface Props {
  entry: Entry;
  // For a connected service.
  tools: Entry[];
  ares: Ares;
  nav: Nav;
}

export function RuleDetail({ entry, tools, ares, nav }: Props) {
  const { target, label } = entry;
  const nameOf = namesOf(ares.apps.value);
  const alerts = ares.alerts.value
    ?.filter((alert) => isAbout(target, alert))
    .sort((a, b) => b.at - a.at)
    .slice(0, RECENT);

  return (
    <article className="rule-detail">
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        {label}
      </h2>
      <p className="muted lead">{about(entry)}</p>
      <ChoiceControl
        title={whenUsed(entry)}
        entry={entry}
        apps={ares.apps.value}
        note={
          ares.protection.isLocked ? 'Protection is off, so this doesn’t count right now.' : undefined
        }
        onChoice={ares.choose}
      />
      <ServiceTools service={entry} tools={tools} onChoice={ares.choose} />
      {alerts && target.kind !== 'new-server' && (
        <section className="detail-section">
          <h3>What last happened</h3>
          {alerts.length === 0 ? (
            <p className="muted">
              Nothing in History.
              {target.kind === 'command' && ' When Ares AI blocks this command, you see it here.'}
            </p>
          ) : (
            <ul className="events" role="list">
              {alerts.map((alert) => (
                <li key={alert.id}>
                  <button
                    type="button"
                    className="line-event"
                    data-key={`event:${alert.id}`}
                    onClick={() =>
                      nav.open({ page: 'activity', history: true, item: alertKey(alert.id) })
                    }
                  >
                    <span className="grow">
                      <span className="row-title">{alertText(alert, nameOf).title}</span>
                      <span className="row-detail">
                        {nameOf(alert.app)}
                        {alert.project && ` in ${alert.project}`}, {longTimeInText(alert.at)}
                      </span>
                    </span>
                    <Icon name="chevron" />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </article>
  );
}
