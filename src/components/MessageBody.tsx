import { FlpButton } from '@flippico/design-system/button';

import { namesOf } from '../apps';
import { explainMessage, foundInMessage, hasClaimedSender, messageAdvice } from '../messages';
import type { MessageAlert } from '../messages';
import { visible } from '../skills';
import type { Ares } from '../useAres';
import { longTime } from '../when';
import { Facts } from './Facts';
import type { Fact } from './Facts';

// The names come from outside.
const Name = ({ name }: { name: string | null }) =>
  name === null ? 'Not known' : <bdi className="one-line">{visible(name)}</bdi>;

interface Props {
  alert: MessageAlert;
  needsUser: boolean;
  ares: Ares;
  onDone: () => void;
}

export function MessageBody({ alert, needsUser, ares, onDone }: Props) {
  const { message, project, at } = alert;
  const app = namesOf(ares.apps.value)(alert.app);
  const { steps, isList } = messageAdvice(alert, app);
  const isUnreadable = message.reason === 'unreadable';
  const facts: Fact[] = isUnreadable
    ? []
    : [
        ['Found', foundInMessage(alert)],
        ['From', <Name name={message.from} />],
        ['To', <Name name={message.to} />],
      ];
  facts.push(['AI tool', app]);
  if (project) facts.push(['Project', project]);
  facts.push(['Time', longTime(at)]);

  return (
    <>
      <p className="muted lead">{explainMessage(alert, app)}</p>
      <Facts facts={facts} />
      <section className="detail-section">
        <h3>What to do</h3>
        {isList ? (
          <ol className="steps">
            {steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
        ) : (
          <p>{steps}</p>
        )}
        {needsUser && (
          <div className="step-actions">
            <FlpButton
              variant="primary"
              onClick={() => void ares.markDone([alert.id]).then((saved) => saved && onDone())}
            >
              Mark as done
            </FlpButton>
          </div>
        )}
      </section>
      {!isUnreadable && (
        <p className="muted small kept-note">
          Ares AI doesn’t store messages, so you can’t read it here.
          {hasClaimedSender(alert) && ' The sender’s name comes from the message and may be wrong.'}
        </p>
      )}
    </>
  );
}
