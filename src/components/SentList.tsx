import { useRef, useState } from 'react';

import { readSent } from '../api';
import type { SentItem, SentText, Session } from '../api';
import { shortPath, splitPath } from '../describe';
import { settle } from '../loaded';
import type { Loaded } from '../loaded';
import { groupOf, sentTitle, sizeText } from '../sessions';
import { count, visible } from '../skills';
import { shortTime } from '../when';
import { Icon } from './Icon';
import { ShowMore } from './ShowMore';

const icons = {
  prompts: 'text',
  files: 'files',
  commands: 'commands',
  tools: 'tools',
  added: 'plus',
} as const;

function Text({ text }: { text: Loaded<SentText | null> }) {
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
              visible(piece.text)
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
          Ares AI hides sensitive values on this page. The provider has received them in full.
        </p>
      )}
      {isCut && <p className="muted small">This is only the start of the text.</p>}
    </>
  );
}

function SentRow({ item, session }: { item: SentItem; session: Session }) {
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
            <span className="sent-title">{sentTitle(item)}</span>
            <span className="row-detail">{about.join(' · ')}</span>
            {found.length > 0 && (
              <span className="sent-flag" data-kind="found">
                <Icon name="warning" size={12} />
                Looks sensitive: {found.join(', ')}
              </span>
            )}
            {hidden > 0 && (
              <span className="sent-flag" data-kind="hidden">
                <Icon name="lock" size={12} />
                Ares AI hid {count(hidden, 'value', 'values')}
              </span>
            )}
          </span>
          <time dateTime={new Date(at).toISOString()}>{shortTime(at)}</time>
          <Icon name="chevron" size={12} />
        </summary>
        {text && (
          <div className="sent-text">
            <Text text={text} />
          </div>
        )}
      </details>
    </li>
  );
}

export function SentList({ items, session }: { items: SentItem[]; session: Session }) {
  return (
    <ShowMore items={items} className="sent-list" label="What was sent, newest first">
      {(item) => <SentRow key={item.id} item={item} session={session} />}
    </ShowMore>
  );
}
