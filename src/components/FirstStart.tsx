import { FlpButton } from '@flippico/design-system/button';
import { FlpCheckbox } from '@flippico/design-system/checkbox';
import { useEffect, useState } from 'react';

import { hasAccount } from '../account';
import type { IconName } from '../alertText';
import type { App, AppId, SkillSummary } from '../api';
import { approvalCommand, inWords, isActive, isLockedOut, isTooOld, updateText } from '../apps';
import { onlyWarns } from '../stage';
import { approvalsFor, bulkApproval, count, formatNumber, isSerious, needsLook } from '../skills';
import type { Ares } from '../useAres';
import type { FirstStep } from '../useFirstStart';
import { Confirm } from './Confirm';
import { Frame } from './Frame';
import { Icon } from './Icon';

// True for every AI tool, also for one that can't ask or doesn't say when a skill starts.
const features: { icon: 'lock' | 'shield' | 'cross'; title: string; text: string }[] = [
  {
    icon: 'lock',
    title: onlyWarns ? 'Warns about sensitive data' : 'Hides keys and passwords',
    text: onlyWarns
      ? 'You hear about it when AI sends keys, passwords or personal data to its provider.'
      : 'Where the tool allows it, AI sees a placeholder and not the value.',
  },
  {
    icon: 'shield',
    title: 'Checks your skills',
    text: 'You see what is risky in them, and decide which ones you approve.',
  },
  { icon: 'cross', title: 'Follows your rules', text: 'You choose what AI may use.' },
];

const Skip = ({ onSkip }: { onSkip: () => void }) => (
  <FlpButton size="l" onClick={onSkip}>
    Not now
  </FlpButton>
);

interface StepProps {
  ares: Ares;
  onNext: () => void;
  onSkip: () => void;
}

function Welcome({ ares, onNext, onSkip }: StepProps) {
  const [hasTried, setHasTried] = useState(false);
  const apps = ares.apps.value ?? [];
  if (!apps.some(({ found }) => found)) {
    return (
      <Frame
        title="No AI tools found"
        text={
          <p className="muted">
            Ares AI works with {inWords(apps.map(({ name }) => name))}. Install one, run it once, and
            come back here.
          </p>
        }
      >
        <div className="first-action first-actions">
          <FlpButton
            size="l"
            variant="primary"
            onClick={() => {
              setHasTried(false);
              void ares.retryApps().then(() => setHasTried(true));
            }}
          >
            Try again
          </FlpButton>
          <Skip onSkip={onSkip} />
        </div>
        <p className="muted small first-note" role="status">
          {hasTried && 'Still not found.'}
        </p>
      </Frame>
    );
  }
  return (
    <Frame
      title={onlyWarns ? 'Know when AI gets your secrets' : 'Keep secrets and bad skills away from AI'}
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
        <FlpButton size="l" variant="primary" onClick={onNext}>
          Continue
        </FlpButton>
        <Skip onSkip={onSkip} />
      </div>
      <p className="muted small first-note">Next, you choose which AI tools to protect.</p>
    </Frame>
  );
}

function ChooseApps({ ares, onNext, onSkip }: StepProps) {
  const found = ares.apps.value?.filter((app) => app.found) ?? [];
  const [left, setLeft] = useState<AppId[]>([]);
  const [atLogin, setAtLogin] = useState(false);
  const { startup, setAtLogin: saveAtLogin, value: account } = ares.account;
  const chosen = found.filter((app) => !isLockedOut(app) && !left.includes(app.id)).map(({ id }) => id);
  const start = async () => {
    if (!(await ares.protect(chosen, true))) return;
    // When this fails, the app says so, and Settings has it too.
    if (atLogin) await saveAtLogin(true);
    onNext();
  };
  const noteOf = (app: App) => {
    if (app.hooksManaged) return 'Your company allows only its own hooks there, so Ares AI can’t protect it.';
    if (isTooOld(app)) return `${updateText(app)} Update it to protect it.`;
    const command = approvalCommand[app.id];
    return command && `After this, type ${command} in ${app.name} and approve the checks from Ares AI.`;
  };

  return (
    <Frame title="Choose what to protect" text={<p className="muted">Ares AI found these AI tools on this Mac.</p>}>
      <ul className="found-rows first-apps" role="list">
        {found.map((app) => {
          const { id, name } = app;
          const note = noteOf(app);
          return (
            <li key={id}>
              <FlpCheckbox
                checked={chosen.includes(id)}
                disabled={isLockedOut(app)}
                aria-describedby={note ? `note-${id}` : undefined}
                onFlpChange={(event) =>
                  setLeft(
                    (event.target as HTMLElement & { checked: boolean }).checked
                      ? left.filter((each) => each !== id)
                      : [...left, id],
                  )
                }
              >
                {name}
              </FlpCheckbox>
              {note && (
                <p className="muted small" id={`note-${id}`}>
                  {note}
                </p>
              )}
            </li>
          );
        })}
      </ul>
      {startup.value && !startup.value.atLogin && (
        <div className="first-startup">
          <FlpCheckbox
            checked={atLogin}
            aria-describedby="startup-note"
            onFlpChange={(event) =>
              setAtLogin((event.target as HTMLElement & { checked: boolean }).checked)
            }
          >
            Open Ares AI when you log in
          </FlpCheckbox>
          <p className="muted small" id="startup-note">
            {hasAccount(account)
              ? 'Ares AI renews your license only while it is open.'
              : 'Your AI tools are checked even when Ares AI is closed.'}
          </p>
        </div>
      )}
      <div className="first-action first-actions stays">
        <FlpButton
          size="l"
          variant="primary"
          disabled={chosen.length === 0}
          onClick={() => void start()}
        >
          {chosen.length === 0 ? 'Protect' : `Protect ${count(chosen.length, 'tool', 'tools')}`}
        </FlpButton>
        <Skip onSkip={onSkip} />
      </div>
      <p className="muted small first-note">
        Ares AI adds its checks to the settings of these tools. You can turn them off at any time.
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

  const title = isActive(ares.apps.value) ? ares.protection.title : 'Your skills';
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
  onChoose: () => void;
  onNext: () => void;
}

export function FirstStart({ step, ares, onChoose, onNext, onLook, onDone }: Props) {
  switch (step) {
    case 'welcome':
      return <Welcome ares={ares} onNext={onChoose} onSkip={onDone} />;
    case 'apps':
      return <ChooseApps ares={ares} onNext={onNext} onSkip={onDone} />;
    case 'skills':
      return <FoundSkills ares={ares} onLook={onLook} onDone={onDone} />;
  }
}
