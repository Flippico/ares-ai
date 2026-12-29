import { timesUsed } from '../targets';
import type { Entry } from '../targets';
import { Choices, SaveError, useChoice } from './ChoiceControl';
import type { Choose } from './ChoiceControl';

function Tool({ entry, service, onChoice }: { entry: Entry; service: Entry; onChoice: Choose }) {
  const state = useChoice(entry, onChoice);
  return (
    <li>
      <div className="tool">
        <span className="grow">
          <span className="row-title">{entry.label}</span>
          <span className="row-detail">
            {entry.hasRule ? 'Own rule' : `Same as ${service.label}`}. {timesUsed(entry.seen)}
          </span>
        </span>
        <Choices label={`When an AI tool uses ${entry.label}`} state={state} />
      </div>
      <SaveError entry={entry} error={state.error} />
    </li>
  );
}

interface Props {
  service: Entry;
  tools: Entry[];
  onChoice: Choose;
}

export function ServiceTools({ service, tools, onChoice }: Props) {
  if (tools.length === 0) return null;
  return (
    <section className="detail-section">
      <h3>Actions of this service</h3>
      <p className="muted">A rule for one action counts more than the rule for its service.</p>
      <ul className="events" role="list">
        {tools
          .toSorted((a, b) => a.label.localeCompare(b.label))
          .map((entry) => (
            <Tool key={entry.key} entry={entry} service={service} onChoice={onChoice} />
          ))}
      </ul>
    </section>
  );
}
