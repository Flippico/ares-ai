import { useId, useState } from 'react';
import type { ReactNode } from 'react';

import type { Approval, SkillSummary } from '../api';
import {
  approvalsFor,
  bulkApproval,
  count,
  formatNumber,
  isOnlyNew,
  ratings,
  skillDetail,
  skillIcon,
  visible,
} from '../skills';
import type { SkillGroup } from '../skills';
import { timesUsed } from '../targets';
import type { Entry } from '../targets';
import { choiceLabel } from './ChoiceControl';
import { Confirm } from './Confirm';
import { Icon } from './Icon';
import { Row } from './Rows';
import { ShowMore } from './ShowMore';

// Groups that were opened or closed by hand. Kept while a skill is open in the small window.
const toggled = new Map<string, boolean>();

interface GroupProps {
  id: string;
  title: string;
  size: number;
  isOpen: boolean;
  isSearching: boolean;
  children: ReactNode;
}

function Group({ id, title, size, isOpen, isSearching, children }: GroupProps) {
  const [choice, setChoice] = useState(() => toggled.get(id));
  const content = useId();
  const open = isSearching || (choice ?? isOpen);
  return (
    <div>
      <h3>
        <button
          type="button"
          className="group-toggle"
          data-key={`group:${id}`}
          aria-expanded={open}
          aria-controls={content}
          aria-disabled={isSearching}
          onClick={() => {
            if (isSearching) return;
            toggled.set(id, !open);
            setChoice(!open);
          }}
        >
          <Icon name={open ? 'down' : 'chevron'} size={12} />
          <bdi className="grow">{title}</bdi>
          <span className="list-count muted">{formatNumber(size)}</span>
        </button>
      </h3>
      <div id={content} hidden={!open}>
        {open && children}
      </div>
    </div>
  );
}

interface Props {
  // The ones to show. `skills` are all of them, for the approval.
  looks: SkillSummary[];
  groups: SkillGroup[];
  rules: Entry[];
  // Where a skill can't be stopped.
  note: string;
  // False while approvals have no effect.
  canApprove: boolean;
  skills: SkillSummary[];
  selected?: string;
  isSearching: boolean;
  isScanning: boolean;
  onOpen: (id: string) => void;
  onApprove: (items: Approval[]) => void;
}

export function SkillList(props: Props) {
  const { looks, groups, rules, note, canApprove, skills, selected, isSearching, isScanning, onOpen, onApprove } = props;
  const onlyNew = skills.filter(isOnlyNew).length;
  const approvals = approvalsFor(skills);
  const shown = groups.reduce((sum, { size }) => sum + size, 0);

  const row = (skill: SkillSummary, icon?: ReactNode) => (
    <Row
      key={skill.id}
      id={skill.id}
      isSelected={skill.id === selected}
      onOpen={onOpen}
      icon={icon}
      title={<bdi>{visible(skill.name)}</bdi>}
      detail={skillDetail(skill)}
      end={
        skill.rating && (
          <span className="row-choice" data-rating={skill.rating.level}>
            {ratings[skill.rating.level].label}
          </span>
        )
      }
    />
  );
  const heading = (title: string, amount: number) => (
    <h2 className="list-label">
      {title} <span className="list-count">{formatNumber(amount)}</span>
    </h2>
  );

  return (
    <>
      {looks.length > 0 && (
        <>
          {heading('Need a look', looks.length)}
          <ul className="rows" role="list" aria-label="Need a look">
            {looks.map((skill) => row(skill, <Icon name={skillIcon(skill)} />))}
          </ul>
        </>
      )}
      {onlyNew > 0 && !isSearching && canApprove && (
        <>
          {heading('New, nothing serious found', onlyNew)}
          <div className="bulk">
            <p className="muted small grow">Skills that changed are never included.</p>
            {approvals.length > 0 && (
              <Confirm
                {...bulkApproval(skills)}
                size="s"
                label={approvals.length === 1 ? 'Approve it' : 'Approve them'}
                disabled={isScanning}
                onConfirm={() => onApprove(approvals)}
              />
            )}
          </div>
        </>
      )}
      {shown > 0 && (
        <>
          {heading(isSearching ? 'Matching skills' : 'All skills', shown)}
          {groups.map(({ key, title, isOwn, size, skills: listed }) => (
            <Group
              key={key}
              id={key}
              title={title}
              size={size}
              isOpen={isOwn || listed.some(({ id }) => id === selected)}
              isSearching={isSearching}
            >
              {listed.length < size && (
                <p className="muted small list-note">
                  {count(size - listed.length, 'is', 'are')} under Need a look.
                </p>
              )}
              <ShowMore items={listed} className="rows" label={title}>
                {(skill) => row(skill)}
              </ShowMore>
            </Group>
          ))}
        </>
      )}
      {rules.length > 0 && (
        <>
          {heading('Skills without files', rules.length)}
          <ul className="rows" role="list" aria-label="Skills without files">
            {rules.map((entry) => (
              <Row
                key={entry.key}
                id={entry.key}
                isSelected={entry.key === selected}
                onOpen={onOpen}
                title={<bdi>{visible(entry.label)}</bdi>}
                detail={timesUsed(entry.seen)}
                end={<span className="row-choice" data-choice={entry.choice}>{choiceLabel(entry.choice)}</span>}
              />
            ))}
          </ul>
        </>
      )}
      {!isSearching && (
        <p className="muted small list-note">
          Skills that are built into an AI tool or come from a connected service have no files that Ares
          AI can check. {note}
        </p>
      )}
    </>
  );
}
