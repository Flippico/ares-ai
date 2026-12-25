import { FlpButton } from '@flippico/design-system/button';
import { useEffect, useMemo } from 'react';

import type { Choice, Target } from '../api';
import type { Nav } from '../nav';
import { pageTitles } from '../nav';
import { isActive } from '../protection';
import { count } from '../skills';
import { entriesOf, inOrder, keyOf } from '../targets';
import type { Entry, GroupId } from '../targets';
import type { Ares } from '../useAres';
import { lastTime } from '../when';
import { AddChoice } from './AddChoice';
import type { AddedKind } from './AddChoice';
import { choiceLabel } from './ChoiceControl';
import { Icon } from './Icon';
import { DetailPane, ListPane } from './Pane';
import { PolicyProblem } from './PolicyProblem';
import { Row } from './Rows';
import { RuleDetail, usage } from './RuleDetail';

const ADD = 'add';
const added: Partial<Record<GroupId, AddedKind>> = { commands: 'command', files: 'path', skills: 'skill' };

function detailOf(entry: Entry) {
  const parts = [
    entry.follows ? `Same as ${entry.follows}` : entry.parent ? entry.detail : '',
    entry.builtIn ? 'Set by Ares AI' : '',
    usage(entry, lastTime),
  ];
  return parts.filter(Boolean).join(' · ') || 'Set by you';
}

interface Props {
  ares: Ares;
  nav: Nav;
  group: GroupId;
  isNarrow: boolean;
  backLabel?: string;
}

export function RulesPage({ ares, nav, group, isNarrow, backLabel }: Props) {
  const { place, search, select, reveal, open, back } = nav;
  const policy = ares.policy.value;
  const title = pageTitles[place.page];
  const entries = useMemo(
    () => (policy ? inOrder(entriesOf(policy)).filter((entry) => entry.group === group) : []),
    [policy, group],
  );
  const query = search?.trim().toLowerCase() ?? '';
  const matches = query ? entries.filter((entry) => entry.search.includes(query)) : entries;
  const rules = matches.filter(({ hasRule }) => hasRule);
  const others = matches.filter(({ hasRule }) => !hasRule);

  const isAdding = place.item === ADD;
  const chosen = entries.find(({ key }) => key === place.item);
  const first = rules[0] ?? others[0];
  const toPick = !isNarrow && !chosen && !isAdding ? first?.key : undefined;
  // Keeps the entry in view while its place in the list changes with the choice.
  useEffect(() => {
    if (toPick !== undefined) select(toPick, true);
  }, [toPick, select]);

  const entry = chosen ?? (isNarrow ? undefined : first);
  const kind = added[group];
  const openItem = (item: string) =>
    isNarrow ? open({ ...place, item, isPicked: false }) : select(item);
  const add = (target: Target, choice: Choice) => ares.addChoice(target, choice);
  const onAdded = (target: Target) => (isNarrow ? back() : reveal(keyOf(target)));

  const detail =
    isAdding && kind ? (
      <DetailPane key={ADD} label={title}>
        <AddChoice kind={kind} onAdd={add} onAdded={onAdded} />
      </DetailPane>
    ) : (
      entry && (
        <DetailPane key={entry.key} label={entry.label}>
          <RuleDetail entry={entry} ares={ares} nav={nav} />
        </DetailPane>
      )
    );
  if (isNarrow && (isAdding || (chosen && !place.isPicked))) return detail;

  const section = (label: string, shown: Entry[]) =>
    shown.length > 0 && (
      <>
        <h2 className="list-label">{label}</h2>
        <ul className="rows" role="list" aria-label={label}>
          {shown.map((each) => (
            <Row
              key={each.key}
              id={each.key}
              isSelected={!isNarrow && !isAdding && each.key === entry?.key}
              onOpen={openItem}
              title={each.isCode ? <code>{each.label}</code> : each.label}
              detail={detailOf(each)}
              end={<span className="row-choice" data-choice={each.choice}>{choiceLabel(each.choice)}</span>}
            />
          ))}
        </ul>
      </>
    );

  const status = ares.status.value;
  return (
    <>
      <ListPane
        nav={nav}
        title={title}
        isNarrow={isNarrow}
        hasTitle
        backLabel={backLabel}
        searchLabel={`Search ${title.toLowerCase()}`}
        action={
          kind &&
          policy && (
            <button
              type="button"
              className="icon-button"
              aria-label="Add a rule"
              title="Add a rule"
              data-key="add"
              onClick={() => openItem(ADD)}
            >
              <Icon name="plus" />
            </button>
          )
        }
      >
        <div role="status">
          {policy && !policy.enabled && (
            <div className="notice-card">
              <p className="grow">Your rules are off, so nothing here is asked about or blocked.</p>
              <FlpButton size="s" onClick={() => void ares.setRules(true)}>
                Turn on
              </FlpButton>
            </div>
          )}
          {policy?.enabled && status && !isActive(status) && (
            <p className="notice-card">Your rules don’t work right now, because protection isn’t on.</p>
          )}
          {query && <span className="sr-only">{count(matches.length, 'match', 'matches')}</span>}
        </div>
        {isNarrow && !policy && (
          <div className="list-note">
            <PolicyProblem ares={ares} />
          </div>
        )}
        {section('Your rules', rules)}
        {section('No rule yet', others)}
        {policy && matches.length === 0 && (
          <p className="muted list-note">
            {query ? 'No matches.' : 'Nothing here yet. This list fills when Claude Code uses something.'}
          </p>
        )}
      </ListPane>
      {!isNarrow &&
        (policy ? (
          (detail ?? <DetailPane label={title}>{null}</DetailPane>)
        ) : (
          <DetailPane label={title}>
            <PolicyProblem ares={ares} />
          </DetailPane>
        ))}
    </>
  );
}
