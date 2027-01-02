import { FlpButton } from '@flippico/design-system/button';
import { FlpCollapse } from '@flippico/design-system/collapse';
import { useState } from 'react';

import type { Item } from '../activity';
import { sourceName } from '../alertText';
import { explain, nextTime, stepsFor, tokenLinks } from '../advice';
import type { Alert } from '../api';
import { namesOf, problemOf } from '../apps';
import { isMessage, messageTitle } from '../messages';
import type { Nav } from '../nav';
import { skillReasonText } from '../rules';
import { count, sourceTitle, visible } from '../skills';
import { entryFor, targetOf } from '../targets';
import type { Ares } from '../useAres';
import { dateAndTime, longTime, mediumDate } from '../when';
import { AppProblem } from './AppProblem';
import { ChoiceControl } from './ChoiceControl';
import { Facts } from './Facts';
import type { Fact } from './Facts';
import { FoundValues } from './FoundValues';
import { IncidentPath } from './IncidentPath';
import { ConnectButton } from './LicenseActions';
import { MessageBody } from './MessageBody';
import { RealOrNot } from './RealOrNot';

// `isShown`: the values are on the page already.
function factsOf(alert: Alert, app: string, isShown: boolean) {
  const { findings, source, project, at } = alert;
  const facts: Fact[] = [];
  if (findings.length > 0 && !isShown) {
    facts.push([
      alert.action === 'masked' ? 'Replaced' : 'Found',
      <FoundValues alert={alert} app={app} />,
    ]);
  }
  const names = { command: 'Command', file: 'File', tool: 'Action', skill: 'Skill', prompt: '', message: 'Message' };
  if (source.name && source.kind !== 'prompt') {
    facts.push([names[source.kind], <code dir="ltr">{visible(source.name)}</code>]);
  }
  facts.push(['AI tool', app]);
  if (project) facts.push(['Project', project]);
  facts.push(['Time', longTime(at)]);
  return facts;
}

interface Props {
  item: Item;
  needsUser: boolean;
  ares: Ares;
  nav: Nav;
  onDone: () => void;
}

function AlertBody({ item, alert, needsUser, ares, nav, onDone }: Props & { alert: Alert }) {
  const { action, source, findings } = alert;
  const policy = ares.policy.value;
  const nameOf = namesOf(ares.apps.value);
  const target = targetOf(source);
  const entry = policy && target && entryFor(policy, target);
  const isAsking = needsUser && action === 'exposed' && findings.length > 0;
  const steps = isAsking ? [] : action === 'exposed' || action === 'warned' ? stepsFor(findings) : [];
  const links = steps.length > 0 ? tokenLinks(findings, ares.tokenPages) : [];
  const rule = entry && (
    <ChoiceControl title={nextTime(entry)} entry={entry} apps={ares.apps.value} onChoice={ares.choose} />
  );
  const hasRuleSection = entry && action !== 'masked' && policy?.enabled;

  return (
    <>
      <p className="muted lead">{explain(alert, nameOf)}</p>
      {isAsking && <RealOrNot key={alert.id} alert={alert} ares={ares} onDone={onDone} />}
      <IncidentPath item={item} ares={ares} />
      <div className="incident-body">
        <Facts facts={factsOf(alert, nameOf(alert.app), isAsking)} />
        {steps.length > 0 && (
          <section className="detail-section">
            <h3>What to do</h3>
            <ol className="steps">
              {steps.map((step) => (
                <li key={step}>{step}</li>
              ))}
            </ol>
            <div className="step-actions">
              {links.map(({ site, kind }) => (
                <FlpButton key={kind} onClick={() => void ares.openTokenPage(kind)}>
                  Open {site}
                </FlpButton>
              ))}
            </div>
          </section>
        )}
        {ares.replaces && source.kind === 'prompt' && (action === 'blocked' || action === 'warned') && (
          <section className="detail-section">
            <h3>Next time a prompt contains sensitive data</h3>
            <p className="muted">
              {ares.blocks
                ? alert.app === 'copilot'
                  ? 'Copilot gets a note instead of your prompt.'
                  : 'Ares AI stops it before it is sent.'
                : 'Ares AI warns you, but the prompt is still sent.'}
            </p>
            <FlpButton
              data-key="to-prompts"
              onClick={() => nav.open({ page: 'settings', item: 'prompts' })}
            >
              Change in Settings
            </FlpButton>
          </section>
        )}
        {action === 'denied' && source.kind === 'file' && (
          <section className="detail-section">
            <h3>Next time an AI tool opens this file</h3>
            <p className="muted">Your rules for folders decide.</p>
            <FlpButton data-key="to-folders" onClick={() => nav.open({ page: 'files' })}>
              Open Folders
            </FlpButton>
          </section>
        )}
        {hasRuleSection &&
          (action === 'exposed' ? (
            // Not a part of what to do, so it stays closed.
            <FlpCollapse
              className="more-options"
              size="s"
              summary={`Choose if AI tools may ${source.kind === 'command' ? 'run' : 'use'} ${sourceName(source)}`}
            >
              {rule}
            </FlpCollapse>
          ) : (
            <div className="detail-divided">{rule}</div>
          ))}
      </div>
    </>
  );
}

function SkillBody({ item, nav, ares }: { item: Item; nav: Nav; ares: Ares }) {
  const { skill, at } = item;
  if (!skill) return null;
  const isBlocked = item.title.endsWith('is blocked');
  const facts: Fact[] = [
    ['Skill', <bdi>{visible(skill.name)}</bdi>],
    ['From', <bdi>{sourceTitle(skill.source)}</bdi>],
  ];
  if (skill.worst) facts.push(['Found', count(skill.findingCount, 'finding', 'findings')]);
  if (at !== undefined) facts.push(['Last alert', longTime(at)]);
  const reason = skill.onlyNewFindings ? 'new-finding' : skill.state === 'approved' ? 'new' : skill.state;

  return (
    <>
      <p className="muted lead">
        {skill.state === 'changed' && !skill.onlyNewFindings
          ? 'Its files changed after you approved it.'
          : skillReasonText(reason)}
        {isBlocked && ' It can’t start until you approve it.'}
      </p>
      <IncidentPath item={item} ares={ares} />
      <div className="incident-body">
        <Facts facts={facts} />
        <section className="detail-section">
          <h3>What to do</h3>
          <ol className="steps">
            <li>
              {skill.state === 'changed' && !skill.onlyNewFindings
                ? 'Look at what was found and at the files that changed.'
                : skill.state === 'unchecked'
                  ? 'Look at why Ares AI can’t check it. Until it can, you can’t approve the skill.'
                  : 'Look at what was found.'}
            </li>
            <li>
              {skill.state === 'unchecked'
                ? 'Turn the skill off if you don’t trust it.'
                : 'Approve the skill, or turn it off if you don’t trust it.'}
            </li>
          </ol>
          <div className="step-actions">
            <FlpButton
              variant="primary"
              data-key="to-skill"
              onClick={() => nav.open({ page: 'skills', item: skill.id })}
            >
              Look at the skill
            </FlpButton>
          </div>
        </section>
      </div>
    </>
  );
}

function ConnectBody({ before, ares }: { before: number; ares: Ares }) {
  const [problem, setProblem] = useState('');
  const lastRefresh = ares.account.value?.lastRefresh;
  const facts: Fact[] = [['Protection stops', mediumDate(before)]];
  if (lastRefresh) facts.unshift(['Last contact', dateAndTime(lastRefresh)]);
  return (
    <>
      <p className="muted lead">
        Ares AI needs to connect by {mediumDate(before)}, or protection stops. Ares AI checks your
        license when it connects.
      </p>
      <Facts facts={facts} />
      <section className="detail-section">
        <h3>What to do</h3>
        <ol className="steps">
          <li>Connect this Mac to the internet.</li>
          <li>Keep Ares AI open until it has connected.</li>
        </ol>
        <div className="step-actions">
          <ConnectButton ares={ares} label="Connect now" onProblem={setProblem} />
          <p className="muted small connect-problem" role="status">
            {problem}
          </p>
        </div>
      </section>
    </>
  );
}

export function ItemDetail(props: Props) {
  const { item, needsUser, ares } = props;
  const problem = item.app && problemOf(item.app);
  if (item.app && problem) return <AppProblem app={item.app} problem={problem} ares={ares} />;
  return (
    <article className="incident">
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        <bdi>{item.alert && isMessage(item.alert) ? messageTitle(item.alert, namesOf(ares.apps.value)(item.alert.app)) : item.title}</bdi>
      </h2>
      {item.connectBefore ? (
        <ConnectBody before={item.connectBefore} ares={ares} />
      ) : item.alert && isMessage(item.alert) ? (
        <MessageBody item={item} alert={item.alert} needsUser={needsUser} ares={ares} onDone={props.onDone} />
      ) : item.alert ? (
        <AlertBody {...props} alert={item.alert} />
      ) : (
        <SkillBody item={item} nav={props.nav} ares={ares} />
      )}
    </article>
  );
}
