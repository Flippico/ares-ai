import { FlpButton } from '@flippico/design-system/button';
import { useRef, useState } from 'react';

import { readSent } from '../api';
import type { Alert, SentItem, SentText, Session } from '../api';
import { shortPath, splitPath } from '../describe';
import { settle } from '../loaded';
import type { Loaded } from '../loaded';
import { groupOf, sentTitle, sizeText, splitPlaceholders } from '../sessions';
import { count, visible } from '../skills';
import { shortTime } from '../when';
import { Icon } from './Icon';
import { Pair, Placeholder } from './Pair';
import { ReplacedTag } from './ReplacedTag';
import { ShowMore } from './ShowMore';

const icons = {
  prompts: 'text',
  files: 'files',
  commands: 'commands',
  tools: 'tools',
  added: 'plus',
} as const;

// What each placeholder in a text stands for, as far as the alerts of the session still say it.
function Replaced({ text, alerts, onOpen }: { text: SentText; alerts: Alert[]; onOpen: (alert: Alert) => void }) {
  const found = text.pieces.flatMap((piece) =>
    piece.label === undefined ? splitPlaceholders(piece.text).filter((_, at) => at % 2 === 1) : [],
  );
  if (found.length === 0) return null;
  return (
    <section className="replaced" aria-label="What was replaced">
      <h4>What was replaced</h4>
      <ul role="list">
        {[...new Set(found)].map((placeholder) => {
          const alert = alerts.find(({ placeholders }) => placeholders?.includes(placeholder));
          const finding = alert?.findings[alert.placeholders?.indexOf(placeholder) ?? -1];
          return (
            <li key={placeholder}>
              {alert && finding ? (
                <>
                  <Pair finding={finding} placeholder={placeholder} />
                  <FlpButton size="s" onClick={() => onOpen(alert)}>
                    Details
                  </FlpButton>
                </>
              ) : (
                <span className="pair">
                  <span className="muted">Not in Activity any more</span>
                  <Placeholder text={placeholder} />
                </span>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

interface TextProps {
  text: Loaded<SentText | null>;
  alerts: Alert[];
  onOpen: (alert: Alert) => void;
}

function Text({ text, alerts, onOpen }: TextProps) {
  if (text.error !== undefined) return <p className="muted small">{text.error}</p>;
  if (text.value === undefined) return <p className="muted small">Loading…</p>;
  if (text.value === null) return <p className="muted small">This is no longer in the conversation.</p>;
  const { pieces, isCut } = text.value;
  return (
    <>
      {pieces.length > 0 && (
        <pre dir="ltr" tabIndex={0} aria-label="Text that was sent">
          {pieces.map((piece, index) =>
            piece.label === undefined ? (
              splitPlaceholders(piece.text).map((part, at) =>
                at % 2 === 1 ? (
                  <mark key={at} className="placeholder" title="Ares AI replaced a value here">
                    {part}
                  </mark>
                ) : (
                  visible(part)
                ),
              )
            ) : (
              <mark key={index} title={piece.label}>
                {piece.text}
              </mark>
            ),
          )}
        </pre>
      )}
      {pieces.some(({ label }) => label !== undefined) && (
        <p className="muted small">
          Values with dots in this text are hidden only here. The provider has received them in full.
        </p>
      )}
      <Replaced text={text.value} alerts={alerts} onOpen={onOpen} />
      {isCut && <p className="muted small">This is only the start of the text.</p>}
    </>
  );
}

interface RowProps {
  item: SentItem;
  session: Session;
  alerts: Alert[];
  onOpen: (alert: Alert) => void;
}

function SentRow({ item, session, alerts, onOpen }: RowProps) {
  const [text, setText] = useState<Loaded<SentText | null>>();
  const latest = useRef(0);
  const { id, at, kind, name, helper, bytes, images, found, hidden, isChecked } = item;
  const folder = kind === 'file' ? shortPath(splitPath(name).folder) : '';
  const about = [
    folder && visible(folder),
    helper && kind !== 'prompt' && 'Helper agent',
    bytes > 0 && sizeText(bytes),
    images > 0 && count(images, 'image', 'images'),
    !isChecked && 'Too large to check for sensitive data',
  ].filter(Boolean);

  return (
    <li>
      <details
        className="sent"
        data-replaced={hidden > 0}
        onToggle={(event) => {
          // Read only when it is opened, and gone when it is closed.
          const current = ++latest.current;
          if (!event.currentTarget.open) return setText(undefined);
          setText({});
          // An answer for a row that was closed meanwhile is dropped.
          void settle(readSent(session.app, session.id, id)).then((next) => {
            if (current === latest.current) setText(next);
          });
        }}
      >
        <summary>
          <Icon name={icons[groupOf(item)]} />
          <span className="grow">
            <span className="sent-title">
              {sentTitle(item)}
              {hidden > 0 && <ReplacedTag number={hidden} />}
            </span>
            <span className="row-detail">{about.join(' · ')}</span>
            {found.length > 0 && (
              <span className="sent-flag" data-kind="found">
                <Icon name="warning" size={12} />
                Looks sensitive: {found.join(', ')}
              </span>
            )}
          </span>
          <time dateTime={new Date(at).toISOString()}>{shortTime(at)}</time>
          <Icon name="chevron" size={12} />
        </summary>
        {text && (
          <div className="sent-text">
            <Text text={text} alerts={alerts} onOpen={onOpen} />
          </div>
        )}
      </details>
    </li>
  );
}

export function SentList({ items, ...rest }: Omit<RowProps, 'item'> & { items: SentItem[] }) {
  return (
    <ShowMore items={items} className="sent-list" label="What was sent, newest first">
      {(item) => <SentRow key={item.id} item={item} {...rest} />}
    </ShowMore>
  );
}
