import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpSegmented } from '@flippico/design-system/segmented';
import { memo, useRef, useState } from 'react';

import type { Choice, Target } from '../api';
import { time } from '../describe';
import type { Entry, GroupId } from '../targets';

const SHOWN = 20;

export const choices: { label: string; value: Choice }[] = [
  { label: 'Allowed', value: 'allow' },
  { label: 'Ask me', value: 'ask' },
  { label: 'Blocked', value: 'block' },
];

const groups: { id: GroupId; title: string; note?: string }[] = [
  {
    id: 'skills',
    title: 'Skills',
    note: 'If you type a skill yourself, Ask me only shows a warning.',
  },
  {
    id: 'commands',
    title: 'Commands',
    note: 'A blocked command can still be started by another program or script.',
  },
  { id: 'files', title: 'Files' },
  {
    id: 'services',
    title: 'Connected services',
    note: 'A choice for one tool counts more than the choice for its service.',
  },
  { id: 'tools', title: 'Other tools' },
];

export type OnChoice = (target: Target, choice: Choice) => Promise<boolean>;

function usage({ seen, builtIn, follows }: Entry) {
  const parts = [];
  if (follows) parts.push(`Same as ${follows}`);
  if (builtIn) parts.push('Set by Ares AI');
  if (seen) {
    const times = seen.count === 1 ? 'once' : `${seen.count} times`;
    parts.push(`Used ${times}, last on ${time.format(seen.lastUsed)}`);
  }
  return parts;
}

interface RowProps {
  entry: Entry;
  // Under its own service, which may be filtered out of the list.
  nested: boolean;
  onChoice: OnChoice;
}

const Row = memo(function Row({ entry, nested, onChoice }: RowProps) {
  const [pending, setPending] = useState<Choice>();
  const latest = useRef(0);

  const change = async (next: Choice) => {
    const current = ++latest.current;
    setPending(next);
    await onChoice(entry.target, next);
    if (current === latest.current) setPending(undefined);
  };

  const serviceIsClear = entry.parent !== undefined && (nested || entry.follows !== undefined);
  const details = [...(entry.detail && !serviceIsClear ? [entry.detail] : []), ...usage(entry)];
  return (
    <li className={nested ? 'nested' : undefined}>
      <div className="grow">
        {entry.isCode ? <code>{entry.label}</code> : <span>{entry.label}</span>}
        {details.length > 0 && <p className="muted">{details.join(' · ')}</p>}
      </div>
      <FlpSegmented
        className="choice"
        size="s"
        label={`${entry.label}${entry.detail && `, ${entry.detail}`}`}
        items={choices}
        value={pending ?? entry.choice}
        onFlpChange={(event) => void change(event.detail.value as Choice)}
      />
    </li>
  );
});

interface GroupProps {
  title: string;
  note?: string;
  entries: Entry[];
  onChoice: OnChoice;
}

function Group({ title, note, entries, onChoice }: GroupProps) {
  const [expanded, setExpanded] = useState(false);
  const keys = new Set(entries.map(({ key }) => key));

  return (
    <FlpCard>
      <h3>{title}</h3>
      {note && <p className="muted">{note}</p>}
      <ul className="choices" role="list" aria-label={title}>
        {entries.slice(0, expanded ? undefined : SHOWN).map((entry) => (
          <Row
            key={entry.key}
            entry={entry}
            nested={entry.parent !== undefined && keys.has(entry.parent)}
            onChoice={onChoice}
          />
        ))}
      </ul>
      {entries.length > SHOWN && (
        <div className="more">
          <FlpButton aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
            {expanded ? `Show the first ${SHOWN}` : `Show all ${entries.length}`}
          </FlpButton>
        </div>
      )}
    </FlpCard>
  );
}

export const ChoiceList = memo(function ChoiceList({
  entries,
  onChoice,
}: {
  entries: Entry[];
  onChoice: OnChoice;
}) {
  return groups.map(({ id, title, note }) => {
    const own = entries.filter((entry) => entry.group === id);
    return (
      own.length > 0 && (
        <Group key={id} title={title} note={note} entries={own} onChoice={onChoice} />
      )
    );
  });
});
