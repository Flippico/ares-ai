import { FlpButton } from '@flippico/design-system/button';
import { FlpCard } from '@flippico/design-system/card';
import { FlpEmpty } from '@flippico/design-system/empty';
import { FlpInput } from '@flippico/design-system/input';
import { FlpSegmented } from '@flippico/design-system/segmented';
import { FlpSkeleton } from '@flippico/design-system/skeleton';
import {
  useCallback,
  useDeferredValue,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react';

import type { Approval, SkillMode, Skills, Status } from '../api';
import { describeDamage, isDamaged } from '../damage';
import type { Loaded } from '../loaded';
import { cancelAll, reducedMotion, sweep } from '../motion';
import { count, groupSkills, lookSummary } from '../skills';
import type { Urgencies } from '../skills';
import { DamageDetails } from './DamageDetails';
import { NewSkills } from './NewSkills';
import { Setting } from './Setting';
import { SkillGroups } from './SkillGroups';
import { SkillPage } from './SkillPage';

const modes: { label: string; value: SkillMode }[] = [
  { label: 'Warn me', value: 'warn' },
  { label: 'Block', value: 'block' },
];

const modeHelp: Record<SkillMode, string> = {
  warn: 'If Claude starts such a skill, Claude Code asks you first. If you start it yourself, you get a warning. A skill with a critical finding is blocked until you approve it.',
  block:
    'Such a skill is blocked until you approve it. Skills that can’t be checked are blocked too, except the ones that are built into Claude Code.',
};

interface Props {
  skills: Loaded<Skills>;
  status: Loaded<Status>;
  scanning: boolean;
  // The skill to open first.
  initial?: string;
  onRules: () => void;
  // Called when the view appears. Returns what to call when it goes away.
  onShow: () => () => void;
  onRetry: () => Promise<boolean>;
  onReset: () => Promise<boolean>;
  onScan: () => void;
  onEnabled: (on: boolean) => Promise<boolean>;
  onMode: (mode: SkillMode) => Promise<boolean>;
  onApprove: (items: Approval[]) => Promise<boolean>;
  onTurnOff: (id: string, off: boolean) => Promise<boolean>;
}

export function SkillCheck({
  skills: { value, error },
  status: { value: status, error: statusError },
  scanning,
  initial,
  onRules,
  onShow,
  onRetry,
  onReset,
  onScan,
  onEnabled,
  onMode,
  onApprove,
  onTurnOff,
}: Props) {
  const [filter, setFilter] = useState('');
  const [selected, setSelected] = useState(initial);
  const [pendingMode, setPendingMode] = useState<SkillMode>();
  const [urgencies] = useState<Urgencies>(() => new Map());
  const title = useRef<HTMLHeadingElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const beam = useRef<HTMLSpanElement>(null);
  const beams = useRef<Animation[]>([]);
  const place = useRef(initial === undefined ? undefined : { id: initial, scroll: 0 });
  const latestMode = useRef(0);

  useEffect(() => onShow(), [onShow]);

  const query = useDeferredValue(filter).trim().toLowerCase();
  const all = value?.skills;
  const matches = useMemo(
    () => (query ? all?.filter(({ name }) => name.toLowerCase().includes(query)) : all) ?? [],
    [all, query],
  );
  const groups = useMemo(() => groupSkills(matches, urgencies), [matches, urgencies]);

  const open = useCallback((id: string) => {
    place.current = { id, scroll: list.current?.closest('.pane')?.scrollTop ?? 0 };
    setSelected(id);
  }, []);
  const summary = selected === undefined ? undefined : all?.find(({ id }) => id === selected);
  const onPage = summary !== undefined && value !== undefined;

  // Also runs when the open skill is gone from the list.
  useLayoutEffect(() => {
    if (onPage || !place.current || !value) return;
    const { id, scroll } = place.current;
    place.current = undefined;
    setSelected(undefined);
    list.current?.closest('.pane')?.scrollTo(0, scroll);
    const row = list.current?.querySelector<HTMLElement>(`[data-skill="${CSS.escape(id)}"]`);
    (row ?? title.current)?.focus({ preventScroll: row !== null });
    row?.scrollIntoView({ block: 'nearest' });
  }, [onPage, selected, value]);

  const damage = isDamaged(error)
    ? describeDamage(error, isDamaged(statusError) ? 'settings' : 'approvals')
    : undefined;
  const inactive =
    value?.enabled &&
    status !== undefined &&
    (status.protection !== 'on' || status.hooksDisabled || !status.claudeFound);
  const mode = pendingMode ?? value?.mode ?? 'warn';

  const scan = () => {
    if (scanning) return;
    cancelAll(beams.current);
    if (beam.current && !reducedMotion()) beams.current = sweep(beam.current, '--scan');
    onScan();
  };

  const changeMode = async (next: SkillMode) => {
    const current = ++latestMode.current;
    setPendingMode(next);
    await onMode(next);
    if (current === latestMode.current) setPendingMode(undefined);
  };

  const thenFocusTitle = async (action: () => Promise<boolean>) => {
    if (await action()) title.current?.focus();
  };

  return (
    <>
      {summary && value && (
        <SkillPage
          key={summary.id}
          summary={summary}
          list={value}
          onBack={() => setSelected(undefined)}
          onApprove={onApprove}
          onTurnOff={onTurnOff}
        />
      )}
      <div hidden={onPage} ref={list}>
        <div className="view" aria-busy={scanning || (!value && error === undefined)}>
          <FlpCard className="scanned above">
            <span className="beam" ref={beam} aria-hidden="true">
              <span />
            </span>
            <div className="hero">
              <div className="grow">
                <h1 ref={title} data-heading="page" tabIndex={-1}>
                  Skills
                </h1>
                <p className="muted">
                  Here you see what is inside your skills. In your rules you decide whether Claude
                  may use them.
                </p>
              </div>
              <FlpButton data-key="skill-rules" onClick={onRules}>
                Rules for skills
              </FlpButton>
            </div>
            {value && (
              <>
                <div className="summary">
                  <div className="grow">
                    <h2>{scanning ? 'Checking your skills' : lookSummary(value.skills)}</h2>
                    <p className="muted">
                      {count(value.skills.length, 'skill', 'skills')} found on this Mac. The check
                      looks for known patterns. This doesn’t prove that a skill is harmless.
                    </p>
                  </div>
                  <FlpButton onClick={scan}>Check again</FlpButton>
                </div>
                <NewSkills
                  skills={value.skills}
                  scanning={scanning}
                  onApprove={(items) => thenFocusTitle(() => onApprove(items))}
                />
                <Setting
                  id="skill-checks"
                  label="Check skills when they start"
                  help="When this is off, skills start without a check. You still see here what was found."
                  checked={value.enabled}
                  onChange={onEnabled}
                />
                <div className="setting">
                  <p>When a skill is new or has changed</p>
                  <FlpSegmented
                    size="s"
                    label="When a skill is new or has changed"
                    items={modes}
                    value={mode}
                    onFlpChange={(event) => void changeMode(event.detail.value as SkillMode)}
                  />
                  <p className="muted">{modeHelp[mode]}</p>
                </div>
              </>
            )}
            <p className="notice" role="status">
              {inactive && 'Skills aren’t checked when they start right now, because protection isn’t on.'}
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
              <FlpEmpty layout="compact" size="s" heading="Can’t load your skills" description={error}>
                <FlpButton onClick={() => void thenFocusTitle(onRetry)}>Try again</FlpButton>
              </FlpEmpty>
            </FlpCard>
          ) : !value || (scanning && value.skills.length === 0) ? (
            <FlpCard>
              <FlpSkeleton size="s" lines={5} />
            </FlpCard>
          ) : value.skills.length === 0 ? (
            <FlpCard>
              <FlpEmpty
                layout="compact"
                size="s"
                heading="No skills yet"
                description="Skills that you install for Claude Code will show up here."
              />
            </FlpCard>
          ) : (
            <>
              <FlpInput
                type="search"
                label="Find a skill"
                spellCheck="false"
                autoCorrect="off"
                value={filter}
                onInput={(event) => setFilter(event.currentTarget.value)}
              />
              <p className="sr-only" role="status">
                {query && count(matches.length, 'match', 'matches')}
              </p>
              {matches.length > 0 ? (
                <SkillGroups
                  groups={groups}
                  searching={query !== ''}
                  onOpen={open}
                  onApprove={onApprove}
                />
              ) : (
                <FlpCard>
                  <FlpEmpty
                    layout="compact"
                    size="s"
                    heading="No matches"
                    description="Try another name."
                  />
                </FlpCard>
              )}
              <p className="muted">
                Skills that are built into Claude Code or come from a connected service have no files
                that Ares AI can check.
              </p>
            </>
          )}
        </div>
      </div>
    </>
  );
}
