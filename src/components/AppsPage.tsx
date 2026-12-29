import { FlpButton } from '@flippico/design-system/button';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import { abilities, uncovered } from '../abilities';
import { hasAccount, isLeftOut } from '../account';
import type { Ability, Account, App } from '../api';
import {
  isOnlyInTrusted,
  isTooOld,
  isWithoutProduct,
  problemOf,
  problemText,
  productText,
  updateText,
} from '../apps';
import { fade, turn } from '../motion';
import { thenFocusHeading } from '../nav';
import type { Nav } from '../nav';
import type { Ares } from '../useAres';
import { longTimeInText } from '../when';
import { AppProblem } from './AppProblem';
import { Icon } from './Icon';
import { CoverageRing } from './CoverageRing';
import { PagePane } from './Pane';
import { LoadProblem } from './PolicyProblem';
import { DetailLoading } from './RulesLoading';
import { Switch } from './Switch';
import { ToolMap } from './ToolMap';
import type { WireKind } from './ToolMap';

interface Covered {
  id: string;
  title: string;
  note?: string;
  // Its place in the ring.
  index?: number;
}

interface GroupProps {
  title: string;
  icon: 'tick' | 'info' | 'none';
  items: Covered[];
  onMark: (index?: number) => void;
}

function Group({ title, icon, items, onMark }: GroupProps) {
  if (items.length === 0) return null;
  return (
    <section className="detail-section">
      <h3>{title}</h3>
      <ul className="coverage" role="list" data-kind={icon}>
        {items.map((item) => (
          <li
            key={item.id}
            data-linked={item.index !== undefined}
            onPointerEnter={() => onMark(item.index)}
            onPointerLeave={() => onMark(undefined)}
          >
            <Icon name={icon} />
            <div className="grow">
              {item.title}
              {item.note && <p className="muted small">{item.note}</p>}
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

const order: Ability[] = ['yes', 'partly', 'no'];

// What the plan leaves out counts as a gap.
const ringOf = ({ can, leftOut = [] }: App) =>
  abilities
    .map(({ id }) => ({ id, answer: leftOut.includes(id) ? ('no' as const) : can[id] }))
    .toSorted((a, b) => order.indexOf(a.answer) - order.indexOf(b.answer));

interface CoverageProps {
  app: App;
  isOn: boolean;
  account?: Account;
  onMark: (index?: number) => void;
}

// The same groups when protection is off, so that the switch doesn't move anything.
function Coverage({ app, isOn, account, onMark }: CoverageProps) {
  const ring = ringOf(app);
  const indexOf = (id: string) => ring.findIndex((each) => each.id === id);
  const { id: appId, name, can, leftOut = [], limits, products } = app;
  const isScanned = !isLeftOut(account, 'skill_scanner');
  const included = abilities.filter(({ id }) => !leftOut.includes(id));
  const withAnswer = (answer: Ability, noteOf: (ability: (typeof abilities)[number]) => string | undefined) =>
    included
      .filter(({ id }) => can[id] === answer)
      .map((ability): Covered => ({
        id: ability.id,
        title: ability.title,
        note: noteOf(ability),
        index: indexOf(ability.id),
      }));

  const impossible = withAnswer('no', ({ no }) => no(name, isScanned));
  if (hasAccount(account) && limits.includes('stops-silently-without-license')) {
    impossible.push({
      id: 'license',
      title: 'Tells you when Ares AI is off',
      note: `If your license ends, only Ares AI tells you, not ${name}.`,
    });
  }
  const isMeant = (code: string) =>
    limits.includes(code) && (code !== 'not-in-local-harness' || products.includes('vscode'));
  const places = Object.entries(uncovered)
    .filter(([code]) => isMeant(code))
    .map(([id, title]): Covered => ({ id, title }));

  return (
    <div className="coverage-groups" data-on={isOn}>
      <Group
        onMark={onMark}
        title={isOn ? `What works in ${name}` : 'What works when you turn it on'}
        icon="tick"
        items={withAnswer('yes', ({ yes }) => yes?.[appId])}
      />
      <Group onMark={onMark} title={`Where ${name} isn’t protected`} icon="none" items={places} />
      <Group
        onMark={onMark}
        title="Works with limits"
        icon="info"
        items={withAnswer('partly', ({ partly }) => partly?.[appId] ?? 'Not in every case.')}
      />
      <Group onMark={onMark} title="Not possible" icon="none" items={impossible} />
      <Group
        onMark={onMark}
        title="Not in your plan"
        icon="none"
        items={abilities.filter(({ id }) => leftOut.includes(id)).map(({ id, title }) => ({ id, title, index: indexOf(id) }))}
      />
    </div>
  );
}

// Fades when the state changes.
function ToolState({ icon, text }: { icon: 'check' | 'off' | 'none' | 'warning'; text: string }) {
  const line = useRef<HTMLParagraphElement>(null);
  const shown = useRef(text);
  useLayoutEffect(() => {
    if (shown.current === text) return undefined;
    shown.current = text;
    const animation = line.current && fade(line.current, 0, 1, '--crossfade');
    return () => animation?.cancel();
  }, [text]);
  return (
    <p className="tool-state" ref={line}>
      <Icon name={icon} />
      {text}
    </p>
  );
}

const isLimited = ({ can, leftOut = [] }: App) => can.hideOutput !== 'yes' || leftOut.length > 0;

function Detail({ app, ares }: { app: App; ares: Ares }) {
  const [marked, setMarked] = useState<number>();
  const { id, name, found } = app;
  const problem = problemOf(app);
  if (problem) return <AppProblem key={id} app={app} problem={problem} ares={ares} />;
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
          {app.products.includes('vscode')
            ? `Ares AI found VS Code, but ${name} hasn’t been used on this Mac yet. Use it once, then check again.`
            : `Ares AI didn’t find ${name} on this Mac. Install it and run it once. Then you can protect it here.`}
        </p>
        <FlpButton className="find-action" onClick={() => thenFocusHeading(ares.checkApp(app))}>
          Check again
        </FlpButton>
      </article>
    );
  }
  const { isPaused = false } = app;
  const isManaged = app.hooksManaged && !isPaused;
  const isOn = app.protection === 'on' && !isPaused && !isManaged;
  const isOld = !isOn && isTooOld(app);
  const hasNoProduct = isWithoutProduct(app) && !isManaged && !isPaused;
  const state = hasNoProduct ? ({ icon: 'none', text: isOn ? 'On' : 'Off' } as const) : stateOf(app);

  const productNote = productText(app);
  const showsCoverage = isOn || (!isManaged && !isPaused && !isOld && !hasNoProduct);

  const notes = (): string[] => {
    if (hasNoProduct) {
      return isOn
        ? ['Ares AI didn’t find Copilot CLI or VS Code on this Mac.']
        : [
            `Ares AI found a folder of ${name}, but not Copilot CLI or VS Code. If you use one of them on this Mac, you can still turn this on.`,
          ];
    }
    const used = app.lastUsed === null ? '' : `Used ${longTimeInText(app.lastUsed)}.`;
    if (isOn) return [isOnlyInTrusted(app) ? `Only in folders that you trust in ${name}.` : '', used];
    const nothing = `Nothing is checked in ${name}.`;
    if (isManaged) return [nothing];
    if (isPaused) {
      return [
        nothing,
        'Protection is off for all AI tools because of your license. Your rules and approvals are kept.',
      ];
    }
    if (isOld) return [nothing, `${updateText(app)} Update it to protect it here.`];
    return ['Nothing is checked. Your rules and approvals are kept.'];
  };

  return (
    <article>
      <div className="tool-head">
        {showsCoverage && (
          <CoverageRing answers={ringOf(app).map(({ answer }) => answer)} isOn={isOn} marked={marked} />
        )}
        <div className="grow">
          {title}
          <ToolState {...state} />
          <p className="muted tool-note">{notes().filter(Boolean).join(' ')}</p>
          {productNote && <p className="muted">{productNote}</p>}
        </div>
        {!isOld && !isManaged && !isPaused && (
          <Switch
            key={id}
            label={`Protect ${name}`}
            checked={isOn}
            onChange={(on) => ares.protect([id], on)}
          />
        )}
      </div>
      {isManaged && (
        <>
          <p className="kept-note">
            Ares AI needs hooks for its checks, and your company allows only its own. You can’t change this in
            Ares AI or in {name}, only your company can.
          </p>
          <div className="skill-actions">
            <FlpButton onClick={() => thenFocusHeading(ares.checkApp(app))}>Check again</FlpButton>
            <FlpButton onClick={() => void ares.showAppSettings(id)}>Show the company’s file</FlpButton>
            {/* Protection was on when the company made its rule. */}
            {app.protection !== 'off' && (
              <FlpButton
                aria-label={`Turn off for ${name}`}
                onClick={() => thenFocusHeading(ares.protect([id], false))}
              >
                Turn off
              </FlpButton>
            )}
          </div>
        </>
      )}
      {!isOn && hasNoProduct && (
        <FlpButton className="find-action" onClick={() => thenFocusHeading(ares.checkApp(app))}>
          Check again
        </FlpButton>
      )}
      {showsCoverage && (
        <div className="tool-body" key={id}>
          <Coverage app={app} isOn={isOn} account={ares.account.value} onMark={setMarked} />
        </div>
      )}
    </article>
  );
}

function stateOf(app: App) {
  const problem = problemOf(app);
  if (problem) return { icon: 'warning', text: problemText(app, problem).short } as const;
  if (!app.found) return { icon: 'none', text: 'Not found on this Mac' } as const;
  const limited = isOnlyInTrusted(app)
    ? 'Protected in trusted folders'
    : isLimited(app)
      ? 'Protected, with limits'
      : 'Protected';
  if (app.hooksManaged && !app.isPaused) return { icon: 'off', text: 'Not allowed by your company' } as const;
  if (isWithoutProduct(app) && !app.isPaused) {
    return { icon: 'none', text: 'Copilot CLI and VS Code not found' } as const;
  }
  return app.protection === 'on' && !app.isPaused
    ? ({ icon: 'check', text: limited } as const)
    : ({ icon: 'off', text: 'Off' } as const);
}

export function wireOf(app: App): WireKind {
  if (!app.found) return 'missing';
  if (problemOf(app)) return 'warn';
  return stateOf(app).icon === 'check' ? 'on' : 'off';
}

interface Props {
  ares: Ares;
  nav: Nav;
  isNarrow: boolean;
  backLabel?: string;
}

export function AppsPage({ ares, nav, isNarrow, backLabel }: Props) {
  const { place, select, back } = nav;
  const { value: apps, error } = ares.apps;
  const found = apps?.filter((app) => app.found) ?? [];
  const missing = apps?.filter((app) => !app.found) ?? [];
  const tools = [...found, ...missing].map((app) => ({
    id: app.id,
    name: app.name,
    kind: wireOf(app),
    isLimited: isOnlyInTrusted(app) || isLimited(app),
  }));
  const working = tools.filter(({ kind }) => kind === 'on').length;
  // The first one that needs the user, if there is one.
  const chosen = apps?.find(({ id }) => id === place.item);
  const app = chosen ?? found.find(problemOf) ?? found[0] ?? missing[0];
  const toPick = chosen ? undefined : app?.id;
  // Stays on this tool once it needs nothing more, for example after a repair.
  useEffect(() => {
    if (toPick !== undefined) select(toPick, true);
  }, [toPick, select]);

  return (
    <PagePane label="AI tools" isNarrow={isNarrow} backLabel={backLabel} onBack={back}>
      <article className="tools-page">
        <header className="tools-head">
          <div className="grow">
            <h1 data-heading="page" tabIndex={-1}>
              AI tools
            </h1>
            {apps && (
              <p className="muted">
                {found.length === 0
                  ? 'None found on this Mac'
                  : `${working} of ${found.length} on this Mac ${working === 1 ? 'is' : 'are'} protected`}
              </p>
            )}
          </div>
          <button
            type="button"
            className="icon-button"
            aria-label="Check again"
            title="Check again"
            data-key="check-apps"
            onClick={({ currentTarget }) => {
              turn(currentTarget.querySelector('.icon'));
              void ares.retryApps().then((loaded) => loaded && ares.announce('AI tools checked.'));
            }}
          >
            <Icon name="refresh" />
          </button>
        </header>
        {app ? (
          <>
            <ToolMap tools={tools} selected={app.id} onSelect={(id) => select(id)} />
            <section className="tool-detail" aria-label={app.name}>
              <Detail app={app} ares={ares} />
            </section>
          </>
        ) : error === undefined ? (
          <div className="tool-detail">
            <p className="sr-only" role="status">
              Looking for your AI tools
            </p>
            <DetailLoading />
          </div>
        ) : (
          <div className="tool-detail">
            <LoadProblem title="Can’t load your AI tools" error={error} onRetry={ares.retryApps} />
          </div>
        )}
      </article>
    </PagePane>
  );
}
