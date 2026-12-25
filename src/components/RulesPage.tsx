import { FlpButton } from '@flippico/design-system/button';
import { useEffect, useMemo, useState } from 'react';

import type { Target } from '../api';
import type { Nav } from '../nav';
import { focusHeading, pageTitles } from '../nav';
import { describeProtection, isActive } from '../protection';
import { addedKinds, detailOf, emptyTexts, groupsOf, isMatch, listed } from '../ruleGroups';
import type { RuleGroup } from '../ruleGroups';
import { count } from '../skills';
import { entriesOf, keyOf, toolsOf } from '../targets';
import type { GroupId } from '../targets';
import type { Ares } from '../useAres';
import { AddRule, addFields } from './AddRule';
import { choiceLabel } from './ChoiceControl';
import { Icon } from './Icon';
import { Notice } from './Notice';
import { BackButton, DetailPane, ListPane, NoMatches } from './Pane';
import { PolicyProblem } from './PolicyProblem';
import { Row } from './Rows';
import { RuleDetail } from './RuleDetail';
import { DetailLoading, ListLoading } from './RulesLoading';

interface Props {
  ares: Ares;
  nav: Nav;
  group: GroupId;
  isNarrow: boolean;
  backLabel?: string;
}

// The dialog stays mounted while the page below it changes, for example with the first rule.
export function RulesPage(props: Props) {
  const { ares, nav, group, isNarrow } = props;
  const [isAdding, setIsAdding] = useState(false);
  const kind = addedKinds[group];

  const onClosed = (target?: Target) => {
    setIsAdding(false);
    if (!target) return;
    ares.announce(`Rule for ${target.name} added.`);
    // After the dialog has given focus back.
    setTimeout(() => (isNarrow ? focusHeading() : nav.reveal(keyOf(target))));
  };
  return (
    <>
      <Rules {...props} onAdd={() => setIsAdding(true)} />
      {isAdding && kind && <AddRule kind={kind} onAdd={ares.choose} onClosed={onClosed} />}
    </>
  );
}

function Rules({ ares, nav, group, isNarrow, backLabel, onAdd }: Props & { onAdd: () => void }) {
  const { place, search, select, open, back } = nav;
  const { value: policy, error } = ares.policy;
  const title = pageTitles[place.page];
  const all = useMemo(() => (policy ? entriesOf(policy) : []), [policy]);
  const entries = useMemo(() => listed(all, group), [all, group]);
  const query = search?.trim().toLowerCase() ?? '';
  const matches = query ? entries.filter((entry) => isMatch(entry, query, all)) : entries;
  const groups = groupsOf(group, matches);

  const chosen = entries.find(({ key }) => key === place.item);
  const first = groups.flatMap((each) => each.entries)[0];
  const toPick = !isNarrow && !chosen ? first?.key : undefined;
  // Keeps the entry in view while its place in the list changes with the choice.
  useEffect(() => {
    if (toPick !== undefined) select(toPick, true);
  }, [toPick, select]);

  const entry = matches.length === 0 ? undefined : (chosen ?? (isNarrow ? undefined : first));
  const kind = addedKinds[group];
  const openItem = (item: string) =>
    isNarrow ? open({ ...place, item, isPicked: false }) : select(item);

  const detail = entry && (
    <DetailPane key={entry.key} label={entry.label}>
      <RuleDetail entry={entry} tools={toolsOf(all, entry)} ares={ares} nav={nav} />
    </DetailPane>
  );
  if (isNarrow && chosen && !place.isPicked) return detail;

  if (policy && entries.length === 0) {
    return (
      <section className="pane page-pane empty-page" aria-label={title}>
        {!isNarrow && (
          <header className="page-head" data-tauri-drag-region>
            {backLabel && <BackButton label={backLabel} onClick={back} />}
          </header>
        )}
        <div className="empty-text">
          <h1 data-heading="page" tabIndex={-1}>
            {emptyTexts[group].title}
          </h1>
          <p className="muted">{emptyTexts[group].text}</p>
          {kind && (
            <FlpButton
              data-key="add"
              onClick={(event) => {
                // The dialog gives focus back to what had it when it opened.
                event.currentTarget.focus();
                onAdd();
              }}
            >
              {addFields[kind].title}
            </FlpButton>
          )}
        </div>
      </section>
    );
  }

  const section = ({ title: label, entries: shown, empty }: RuleGroup) =>
    (shown.length > 0 || (empty && !query)) && (
      <div key={label}>
        <h2 className="list-label">{label}</h2>
        {shown.length === 0 && <p className="muted small list-note">{empty}</p>}
        <ul className="rows" role="list" aria-label={label}>
          {shown.map((each) => (
            <Row
              key={each.key}
              id={each.key}
              isSelected={!isNarrow && each.key === entry?.key}
              onOpen={openItem}
              title={each.isCode ? <code>{each.label}</code> : each.label}
              detail={detailOf(each, all)}
              end={<span className="row-choice" data-choice={each.choice}>{choiceLabel(each.choice)}</span>}
            />
          ))}
        </ul>
      </div>
    );

  const isLoading = !policy && error === undefined;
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
              aria-haspopup="dialog"
              data-key="add"
              onClick={onAdd}
            >
              <Icon name="plus" />
            </button>
          )
        }
      >
        <div role="status">
          {policy && !policy.enabled && (
            <Notice isOff title="Your rules are off" text="Nothing here is asked about or blocked.">
              <FlpButton size="s" onClick={() => void ares.setRules(true)}>
                Turn on
              </FlpButton>
            </Notice>
          )}
          {policy?.enabled && status && !isActive(status) && (
            <Notice
              isOff={status.protection === 'off'}
              title={describeProtection(ares.status).title}
              text={`Your rules ${status.protection === 'broken' ? 'may not' : 'don’t'} work right now.`}
            />
          )}
          {query && <span className="sr-only">{count(matches.length, 'match', 'matches')}</span>}
        </div>
        {isLoading && <ListLoading label="Loading your rules" />}
        {isNarrow && error !== undefined && !policy && (
          <div className="list-note">
            <PolicyProblem ares={ares} />
          </div>
        )}
        {groups.map(section)}
        {query && policy && matches.length === 0 && <NoMatches />}
      </ListPane>
      {!isNarrow &&
        (detail ?? (
          <DetailPane label={title}>
            {isLoading ? <DetailLoading /> : !policy && <PolicyProblem ares={ares} />}
          </DetailPane>
        ))}
    </>
  );
}
