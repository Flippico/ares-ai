import { FlpButton } from '@flippico/design-system/button';

import type { Ability, Abilities, App, AppId } from '../api';
import { isOnlyInTrusted, isTooOld, problemOf, problemText, updateText } from '../apps';
import { thenFocusHeading } from '../nav';
import type { Nav } from '../nav';
import type { Ares } from '../useAres';
import { longTimeInText } from '../when';
import { AppProblem } from './AppProblem';
import { Icon } from './Icon';
import { DetailPane, ListPane } from './Pane';
import { LoadProblem } from './PolicyProblem';
import { Row } from './Rows';
import { DetailLoading, ListLoading } from './RulesLoading';
import { Switch } from './Switch';

interface AbilityText {
  id: keyof Abilities;
  title: string;
  partly: string;
  no: (name: string) => string;
}

const abilities: AbilityText[] = [
  {
    id: 'checkPrompts',
    title: 'Checks your prompts',
    partly: 'Only some prompts.',
    no: (name) => `Ares AI can’t check what you write in ${name}.`,
  },
  {
    id: 'followRules',
    title: 'Follows your rules',
    partly: 'Only for some calls.',
    no: (name) => `Your rules don’t count in ${name}.`,
  },
  {
    id: 'ask',
    title: 'Asks you first',
    partly: 'Some calls can’t ask. Ares AI blocks those instead.',
    no: (name) => `${name} can’t ask you first. Ares AI blocks the call instead.`,
  },
  {
    id: 'hideOutput',
    title: 'Hides keys and passwords in files and command output',
    partly: 'Only in some kinds of output.',
    no: (name) => `${name} can see the values.`,
  },
  {
    id: 'hideFailedOutput',
    title: 'Hides them when a command fails',
    partly: 'Only for some commands.',
    no: (name) => `${name} can see the values in the output of failed commands.`,
  },
  {
    id: 'subagents',
    title: 'Checks helper agents too',
    partly: 'Only some checks count for helper agents.',
    no: () => 'What helper agents do is not checked.',
  },
  {
    id: 'checkSkills',
    title: 'Stops skills you haven’t approved',
    partly: 'Only in some cases.',
    no: (name) => `${name} doesn’t tell Ares AI when a skill starts. Ares AI scans the skills, but can’t stop one.`,
  },
];

// Where the limit of an app is known more exactly.
const limits: Partial<Record<keyof Abilities, Partial<Record<AppId, string>>>> = {
  checkPrompts: {
    opencode:
      'opencode doesn’t show warnings, so you see them only in Ares AI. A blocked prompt is replaced by a message that says why.',
  },
  followRules: {
    codex: 'Codex reads files with commands, so a folder rule doesn’t stop that. Its own web search is not covered.',
  },
  hideOutput: {
    codex: 'Not in its own web search, or while a command is still running.',
    kimi: 'Only in the first 2,000 characters of an output.',
    opencode: 'Not for commands that run in the background.',
  },
  hideFailedOutput: { codex: 'Only for commands.', gemini: 'Not when the action itself crashes.' },
  checkSkills: {
    kimi: 'Only when the AI starts them, not when you type their name.',
    gemini: 'Only when the AI starts them.',
  },
};

const answers = {
  yes: { label: 'Works', icon: 'tick' },
  partly: { label: 'Partly', icon: 'info' },
  no: { label: 'Not possible', icon: 'none' },
} as const satisfies Record<Ability, { label: string; icon: string }>;

function WhatWorks({ id: app, name, can }: App) {
  return (
    <section className="detail-section">
      <h3>What works in {name}</h3>
      <ul className="found-rows abilities" role="list">
        {abilities.map(({ id, title, partly, no }) => {
          const answer = can[id];
          const { label, icon } = answers[answer];
          return (
            <li key={id} data-answer={answer}>
              <Icon name={icon} />
              <div className="grow">
                {title}
                {answer !== 'yes' && (
                  <p className="muted small">{answer === 'partly' ? (limits[id]?.[app] ?? partly) : no(name)}</p>
                )}
              </div>
              <span className="row-choice">{label}</span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function Detail({ app, ares }: { app: App; ares: Ares }) {
  const { id, name, found } = app;
  const problem = problemOf(app);
  if (problem) return <AppProblem app={app} problem={problem} ares={ares} />;
  const title = (
    <h2 className="detail-title grow" data-heading="item" tabIndex={-1}>
      {name}
    </h2>
  );
  if (!found) {
    return (
      <article>
        {title}
        <p className="muted lead">
          Ares AI didn’t find {name} on this Mac. Install it and run it once. Then you can protect it
          here.
        </p>
        <FlpButton className="find-action" onClick={() => thenFocusHeading(ares.checkApp(app))}>
          Check again
        </FlpButton>
      </article>
    );
  }
  const isOn = app.protection === 'on';
  const isOld = !isOn && isTooOld(app);
  const used = app.lastUsed === null ? '' : ` Used ${longTimeInText(app.lastUsed)}.`;
  const where = isOnlyInTrusted(app)
    ? `Protected in folders that you trust in ${name}. In other folders nothing is checked.`
    : 'Protected.';
  return (
    <article className="rule-detail">
      <div className="title-row">
        {title}
        {!isOld && (
          <Switch
            label={`Protect ${name}`}
            checked={isOn}
            onChange={(on) => ares.protect([id], on)}
          />
        )}
      </div>
      <p className="muted lead">{isOn ? `${where}${used}` : `Off. Nothing is checked in ${name}.`}</p>
      {isOn ? (
        <WhatWorks {...app} />
      ) : (
        <p className="muted kept-note">
          {isOld
            ? `${updateText(app)} Update it to protect it here.`
            : 'Your rules and approvals are kept. They count again when you turn it on.'}
        </p>
      )}
    </article>
  );
}

function stateOf(app: App) {
  const problem = problemOf(app);
  if (problem) return { icon: 'warning', text: problemText(app, problem).short } as const;
  if (!app.found) return { icon: 'none', text: 'Not found on this Mac' } as const;
  return app.protection === 'on'
    ? ({ icon: 'check', text: isOnlyInTrusted(app) ? 'Protected in trusted folders' : 'Protected' } as const)
    : ({ icon: 'off', text: 'Off' } as const);
}

interface Props {
  ares: Ares;
  nav: Nav;
  isNarrow: boolean;
  backLabel?: string;
}

export function AppsPage({ ares, nav, isNarrow, backLabel }: Props) {
  const { place, open, select } = nav;
  const { value: apps, error } = ares.apps;
  const found = apps?.filter((app) => app.found) ?? [];
  const missing = apps?.filter((app) => !app.found) ?? [];
  const chosen = apps?.find(({ id }) => id === place.item);
  // The first one that needs the user, if there is one.
  const app = chosen ?? (isNarrow ? undefined : (found.find(problemOf) ?? found[0] ?? missing[0]));

  const detail = app && (
    <DetailPane key={app.id} label={app.name}>
      <Detail app={app} ares={ares} />
    </DetailPane>
  );
  if (isNarrow && detail && !place.isPicked) return detail;

  const isLoading = !apps && error === undefined;
  const problem = !apps && error !== undefined && (
    <LoadProblem title="Can’t load your AI tools" error={error} onRetry={ares.retryApps} />
  );
  const group = (title: string, shown: App[]) =>
    shown.length > 0 && (
      <>
        <h2 className="list-label">{title}</h2>
        <ul className="rows" role="list" aria-label={title}>
          {shown.map((each) => {
            const { icon, text } = stateOf(each);
            return (
              <Row
                key={each.id}
                id={each.id}
                isSelected={!isNarrow && each.id === app?.id}
                onOpen={(item) =>
                  isNarrow ? open({ ...place, item, isPicked: false }) : select(item)
                }
                icon={<Icon name={icon} />}
                title={each.name}
                detail={text}
              />
            );
          })}
        </ul>
      </>
    );

  return (
    <>
      <ListPane
        nav={nav}
        title="AI tools"
        isNarrow={isNarrow}
        hasTitle
        backLabel={backLabel}
        action={
          <button
            type="button"
            className="icon-button"
            aria-label="Check again"
            title="Check again"
            data-key="check-apps"
            onClick={() => {
              void ares.retryApps().then((loaded) => loaded && ares.announce('AI tools checked.'));
            }}
          >
            <Icon name="refresh" />
          </button>
        }
      >
        {isLoading && <ListLoading label="Looking for your AI tools" />}
        {isNarrow && problem && <div className="list-note">{problem}</div>}
        {group('Found on this Mac', found)}
        {group('Not installed', missing)}
      </ListPane>
      {!isNarrow &&
        (detail ?? (
          <DetailPane label="AI tools">{isLoading ? <DetailLoading /> : problem}</DetailPane>
        ))}
    </>
  );
}
