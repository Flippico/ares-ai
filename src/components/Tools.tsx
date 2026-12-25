import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpEmpty } from '@flippico/design-system/empty';
import { FlpInput } from '@flippico/design-system/input';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import { useDeferredValue, useMemo, useRef, useState } from 'react';

import type { Choice, Policy, Status, Target } from '../api';
import { describeDamage, isDamaged } from '../damage';
import type { Loaded } from '../loaded';
import { entriesOf, inOrder } from '../targets';
import type { Ranks } from '../targets';
import { AddChoice } from './AddChoice';
import { ChoiceList } from './ChoiceList';
import type { OnChoice } from './ChoiceList';
import { DamageDetails } from './DamageDetails';
import { Setting } from './Setting';

const FILTER_FROM = 10;

interface ChoicesProps {
  policy: Policy;
  onChoice: OnChoice;
  onAdd: (target: Target, choice: Choice) => Promise<string>;
}

function Choices({ policy, onChoice, onAdd }: ChoicesProps) {
  const [adding, setAdding] = useState(false);
  const [filter, setFilter] = useState('');
  const [ranks] = useState<Ranks>(() => new Map());
  const query = useDeferredValue(filter).trim().toLowerCase();
  const entries = useMemo(() => inOrder(entriesOf(policy), ranks), [policy, ranks]);
  const matches = useMemo(
    () => (query ? entries.filter((entry) => entry.search.includes(query)) : entries),
    [entries, query],
  );

  const add = async (target: Target, choice: Choice) => {
    const error = await onAdd(target, choice);
    if (!error) setFilter('');
    return error;
  };

  return (
    <section className="view" aria-labelledby="choices-title">
      <div className="section-head">
        <h2 id="choices-title">Your choices</h2>
        <FlpButton size="s" aria-expanded={adding} onClick={() => setAdding(!adding)}>
          {adding ? 'Close' : 'Add a choice'}
        </FlpButton>
      </div>
      {adding && (
        <FlpCard>
          <AddChoice onAdd={add} />
        </FlpCard>
      )}
      {(entries.length > FILTER_FROM || filter) && (
        <FlpInput
          type="search"
          label="Find a skill or tool"
          spellCheck="false"
          autoCorrect="off"
          value={filter}
          onInput={(event) => setFilter(event.currentTarget.value)}
        />
      )}
      <p className="sr-only" role="status">
        {query && (matches.length === 1 ? '1 match' : `${matches.length} matches`)}
      </p>
      {matches.length > 0 ? (
        <ChoiceList entries={matches} onChoice={onChoice} />
      ) : (
        <FlpCard>
          <FlpEmpty
            layout="compact"
            size="s"
            heading={query ? 'No matches' : 'Nothing here yet'}
            description={
              query
                ? 'Try another word.'
                : 'Skills and tools show up here after Claude Code uses them.'
            }
          />
        </FlpCard>
      )}
    </section>
  );
}

interface Props extends Omit<ChoicesProps, 'policy'> {
  policy: Loaded<Policy>;
  status: Loaded<Status>;
  onRetry: () => Promise<boolean>;
  onReset: () => Promise<boolean>;
  onEnabled: (on: boolean) => Promise<boolean>;
}

export function Tools({
  policy,
  status: { value: status, error: statusError },
  onRetry,
  onReset,
  onEnabled,
  onChoice,
  onAdd,
}: Props) {
  const title = useRef<HTMLHeadingElement>(null);
  const { value, error } = policy;
  // Damaged settings make both loads fail, damaged choices only this one.
  const damage = isDamaged(error)
    ? describeDamage(error, isDamaged(statusError) ? 'settings' : 'choices')
    : undefined;
  const inactive =
    value?.enabled &&
    status !== undefined &&
    (status.protection !== 'on' || status.hooksDisabled || !status.claudeFound);

  // The button goes away on success, so focus moves to the heading.
  const thenFocusTitle = async (action: () => Promise<boolean>) => {
    if (await action()) title.current?.focus();
  };

  return (
    <div className="view" aria-busy={!value && error === undefined}>
      <FlpCard>
        <h1 ref={title} tabIndex={-1}>
          Skills and tools
        </h1>
        <p className="muted">
          Choose what Claude Code may use on this Mac. Ares AI only makes things stricter. Allowed
          still follows Claude Code’s own permissions.
        </p>
        {value && (
          <Setting
            id="choices"
            label="Use my choices"
            help="When this is off, nothing below is asked about or blocked."
            checked={value.enabled}
            onChange={onEnabled}
          />
        )}
        <p className="notice" role="status">
          {inactive && 'Your choices don’t work right now. Check the Protection view.'}
        </p>
      </FlpCard>
      {damage ? (
        <FlpCard>
          <h2>{damage.title}</h2>
          <p className="muted">{damage.text}</p>
          <DamageDetails more={damage.more} file={damage.file} />
          <div className="more">
            <FlpButton variant="primary" onClick={() => void thenFocusTitle(onReset)}>
              Use safe settings
            </FlpButton>
          </div>
        </FlpCard>
      ) : error !== undefined ? (
        <FlpCard>
          <FlpEmpty
            layout="compact"
            size="s"
            heading="Can’t load skills and tools"
            description={error}
          >
            <FlpButton onClick={() => void thenFocusTitle(onRetry)}>Try again</FlpButton>
          </FlpEmpty>
        </FlpCard>
      ) : !value ? (
        <FlpCard>
          <FlpSkeleton size="s" lines={5} />
        </FlpCard>
      ) : (
        <Choices policy={value} onChoice={onChoice} onAdd={onAdd} />
      )}
    </div>
  );
}
