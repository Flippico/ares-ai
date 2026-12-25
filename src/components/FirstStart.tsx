import { FlpButton } from '@flippico/design-system/button';
import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';

import { ai } from '../ai';
import type { IconName } from '../alertText';
import type { SkillSummary } from '../api';
import { focusHeading } from '../nav';
import { isActive } from '../protection';
import { approvalsFor, bulkApproval, count, formatNumber, isSerious, needsLook } from '../skills';
import type { Ares } from '../useAres';
import type { FirstStep } from '../useFirstStart';
import { Confirm } from './Confirm';
import { Icon, Mark } from './Icon';

function Frame({ title, text, children }: { title: string; text?: ReactNode; children: ReactNode }) {
  useEffect(focusHeading, [title]);
  return (
    <main className="first-start">
      <div className="first-drag" data-tauri-drag-region />
      <div className="first-content">
        <div className="first-mark" aria-hidden="true">
          <Mark size={56} />
        </div>
        <h1 data-heading="page" tabIndex={-1}>
          {title}
        </h1>
        {text}
        {children}
      </div>
    </main>
  );
}

const features: { icon: 'lock' | 'shield' | 'cross'; title: string; text: string }[] = [
  {
    icon: 'lock',
    title: 'Hides keys and passwords',
    text: `${ai.model} sees a placeholder and not the value.`,
  },
  {
    icon: 'shield',
    title: 'Checks your skills',
    text: 'You’re asked before a new or changed skill starts.',
  },
  { icon: 'cross', title: 'Follows your rules', text: `You choose what ${ai.model} may use.` },
];

interface WelcomeProps {
  ares: Ares;
  onNext: () => void;
  onSkip: () => void;
}

function Welcome({ ares, onNext, onSkip }: WelcomeProps) {
  const [hasTried, setHasTried] = useState(false);
  const skip = (
    <FlpButton size="l" variant="text" onClick={onSkip}>
      Not now
    </FlpButton>
  );
  if (!ares.status.value?.claudeFound) {
    return (
      <Frame
        title={`${ai.app} not found`}
        text={
          <p className="muted">
            Ares AI works with {ai.app}. Install it, run it once, and come back here.
          </p>
        }
      >
        <div className="first-action first-actions">
          <FlpButton
            size="l"
            variant="primary"
            onClick={() => {
              setHasTried(false);
              void ares.retryStatus().then(() => setHasTried(true));
            }}
          >
            Try again
          </FlpButton>
          {skip}
        </div>
        <p className="muted small first-note" role="status">
          {hasTried && 'Still not found.'}
        </p>
      </Frame>
    );
  }
  return (
    <Frame
      title={`Keep secrets and bad skills away from ${ai.app}`}
      text={
        <p className="muted first-extra">Ares AI works quietly and tells you when something needs you.</p>
      }
    >
      <ul className="features" role="list">
        {features.map(({ icon, title, text }) => (
          <li key={title}>
            <Icon name={icon} />
            <div>
              <strong>{title}</strong>
              <p className="muted">{text}</p>
            </div>
          </li>
        ))}
      </ul>
      <div className="first-action first-actions">
        <FlpButton
          size="l"
          variant="primary"
          onClick={() => void ares.protect(true).then((saved) => saved && onNext())}
        >
          Turn on protection
        </FlpButton>
        {skip}
      </div>
      <p className="muted small first-note">
        Ares AI adds its checks to your {ai.app} settings. You can turn them off at any time.
      </p>
    </Frame>
  );
}

function summaryOf(skills: SkillSummary[]) {
  const serious = skills.filter(isSerious).length;
  const unchecked = skills.filter((skill) => !isSerious(skill) && skill.state === 'unchecked').length;
  const rows: { icon: IconName | 'none'; text: string; amount: number }[] = [
    { icon: 'stop', text: 'With critical or high findings', amount: serious },
    { icon: 'info', text: 'Nothing serious found', amount: skills.length - serious - unchecked },
    { icon: 'none', text: 'Can’t be checked', amount: unchecked },
  ];
  return rows.filter(({ amount }) => amount > 0);
}

interface SkillsProps {
  ares: Ares;
  onLook: () => void;
  onDone: () => void;
}

function FoundSkills({ ares, onLook, onDone }: SkillsProps) {
  const { value, error } = ares.skills;
  const skills = value?.skills ?? [];
  const isLoading = error === undefined && (!value || (ares.scanning && skills.length === 0));
  const hasNothing = !isLoading && skills.length === 0;
  // Without skills there is nothing to decide here.
  useEffect(() => {
    if (hasNothing) onDone();
  }, [hasNothing, onDone]);

  const title = isActive(ares.status.value) ? 'Protection is on' : 'Your skills';
  if (isLoading || hasNothing) {
    return (
      <Frame title={title} text={<p className="muted" role="status">Checking your skills</p>}>
        {null}
      </Frame>
    );
  }
  const approvals = approvalsFor(skills);
  const left = skills.filter(needsLook).length;
  return (
    <Frame
      title={title}
      text={
        <p className="muted">
          Ares AI found {count(skills.length, 'skill', 'skills')} on this Mac.
          {approvals.length > 0 && ' Approve the ones you know, so they start without a question.'}
        </p>
      }
    >
      <ul className="found-rows first-rows" role="list">
        {summaryOf(skills).map(({ icon, text, amount }) => (
          <li key={text}>
            <Icon name={icon} />
            <span className="grow">{text}</span>
            <strong>{formatNumber(amount)}</strong>
          </li>
        ))}
      </ul>
      <div className="first-action first-actions">
        {approvals.length > 0 && (
          <Confirm
            {...bulkApproval(skills)}
            size="l"
            variant="primary"
            label={`Approve ${count(approvals.length, 'skill', 'skills')}`}
            disabled={ares.scanning}
            onConfirm={() => void ares.approve(approvals).then((saved) => saved && onDone())}
          />
        )}
        <FlpButton size="l" variant={approvals.length > 0 ? 'default' : 'primary'} onClick={onLook}>
          Look at them first
        </FlpButton>
      </div>
      <p className="muted small first-note">
        This doesn’t prove that a skill is harmless.
        {left > 0 && ` ${left === 1 ? 'The one' : `The ${formatNumber(left)}`} with findings ${left === 1 ? 'is' : 'are'} left out.`}
      </p>
    </Frame>
  );
}

interface Props extends SkillsProps {
  step: FirstStep;
  onNext: () => void;
}

export function FirstStart({ step, ares, onNext, onLook, onDone }: Props) {
  return step === 'welcome' ? (
    <Welcome ares={ares} onNext={onNext} onSkip={onDone} />
  ) : (
    <FoundSkills ares={ares} onLook={onLook} onDone={onDone} />
  );
}
