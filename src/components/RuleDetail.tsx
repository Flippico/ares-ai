import { alertKey } from '../activity';
import { whenClaude } from '../advice';
import { alertText } from '../alertText';
import type { Nav } from '../nav';
import { count } from '../skills';
import { isAbout } from '../targets';
import type { Entry } from '../targets';
import type { Ares } from '../useAres';
import { longTimeInText } from '../when';
import { ChoiceControl } from './ChoiceControl';
import { Icon } from './Icon';

const RECENT = 5;

export function usage({ seen, target }: Entry, last: (at: number) => string) {
  // Ares AI doesn't record which paths are used.
  if (target.kind === 'path' || target.kind === 'new-server') return '';
  if (!seen) return 'Not used yet';
  return `Used ${seen.count === 1 ? 'once' : count(seen.count, '', 'times')}, ${last(seen.lastUsed)}`;
}

export function RuleDetail({ entry, ares, nav }: { entry: Entry; ares: Ares; nav: Nav }) {
  const { target, label, detail, choice, follows, builtIn } = entry;
  const alerts = ares.alerts.value
    ?.filter((alert) => isAbout(target, alert))
    .sort((a, b) => b.at - a.at)
    .slice(0, RECENT);
  const facts = [detail, usage(entry, (at) => `last ${longTimeInText(at)}`), builtIn && 'Set by Ares AI'];

  return (
    <article className="rule-detail">
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        {label}
      </h2>
      <p className="muted lead">{facts.filter(Boolean).join(' · ')}</p>
      <ChoiceControl
        title={whenClaude(target)}
        target={target}
        choice={choice}
        follows={follows}
        onChoice={ares.choose}
      />
      {alerts && target.kind !== 'new-server' && (
        <section className="detail-section">
          <h3>What last happened</h3>
          {alerts.length === 0 ? (
            <p className="muted">Nothing in History.</p>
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
                      <span className="row-title">{alertText(alert).title}</span>
                      <span className="row-detail">
                        {[alert.project, longTimeInText(alert.at)].filter(Boolean).join(', ')}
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
