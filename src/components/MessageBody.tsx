import { FlpButton } from '@flippico/design-system/button';

import type { Item } from '../activity';
import { tokenLinks } from '../advice';
import { namesOf } from '../apps';
import { explainMessage, foundInMessage, hasClaimedSender, isSeen, messageAdvice } from '../messages';
import type { MessageAlert } from '../messages';
import { visible } from '../skills';
import type { Ares } from '../useAres';
import { longTime } from '../when';
import { Facts } from './Facts';
import type { Fact } from './Facts';
import { IncidentPath } from './IncidentPath';
import { LongName } from './LongName';
import { RealOrNot } from './RealOrNot';

// The names come from outside.
const Name = ({ name }: { name: string | null }) =>
  name === null ? 'Not known' : <LongName name={visible(name)} />;

interface Props {
  item: Item;
  alert: MessageAlert;
  needsUser: boolean;
  ares: Ares;
  onDone: () => void;
}

export function MessageBody({ item, alert, needsUser, ares, onDone }: Props) {
  const { message, project, at } = alert;
  const app = namesOf(ares.apps.value)(alert.app);
  const { steps, isList } = messageAdvice(alert, app);
  const isAsking = needsUser && isSeen(alert);
  const links = isSeen(alert) ? tokenLinks(alert.findings, ares.tokenPages) : [];
  const isUnreadable = message.reason === 'unreadable';
  const facts: Fact[] = isUnreadable
    ? []
    : [
        ...(isAsking ? [] : [['Found', foundInMessage(alert)] satisfies Fact]),
        ['From', <Name name={message.from} />],
        ['To', <Name name={message.to} />],
      ];
  facts.push(['AI tool', app]);
  if (project) facts.push(['Project', project]);
  facts.push(['Time', longTime(at)]);

  return (
    <>
      <p className="muted lead">{explainMessage(alert, app)}</p>
      {isAsking && <RealOrNot key={alert.id} alert={alert} ares={ares} onDone={onDone} />}
      <IncidentPath item={item} ares={ares} />
      <div className="incident-body">
        <Facts facts={facts} />
        {!isAsking && (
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
            {(needsUser || links.length > 0) && (
              <div className="step-actions">
                {needsUser && (
                  <FlpButton
                    variant="primary"
                    onClick={() => void ares.markDone([alert.id]).then((saved) => saved && onDone())}
                  >
                    Mark as done
                  </FlpButton>
                )}
                {links.map(({ site, kind }) => (
                  <FlpButton key={kind} onClick={() => void ares.openTokenPage(kind)}>
                    Open {site}
                  </FlpButton>
                ))}
              </div>
            )}
          </section>
        )}
        {!isUnreadable && (
          <p className="muted small kept-note">
            Ares AI doesn’t store messages, so you can’t read it here.
            {hasClaimedSender(alert) && ' The sender’s name comes from the message and may be wrong.'}
          </p>
        )}
      </div>
    </>
  );
}
