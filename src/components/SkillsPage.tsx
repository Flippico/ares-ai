import { FlpButton } from '@flippico/design-system/button';
import { useDeferredValue, useEffect, useMemo, useRef } from 'react';

import { isLeftOut } from '../account';
import { coverage, isActive, skillNote } from '../apps';
import { isDamaged } from '../damage';
import { cancelAll, reducedMotion, sweep } from '../motion';
import { focusHeading, thenFocusHeading } from '../nav';
import type { Nav } from '../nav';
import { count, groupSkills, needsLook, visible, worstFirst } from '../skills';
import { entriesOf, inOrder } from '../targets';
import type { Ares } from '../useAres';
import { Icon } from './Icon';
import { Menu } from './Menu';
import { Notice } from './Notice';
import { Paywall } from './Paywall';
import { DetailPane, EmptyPage, ListPane, NoMatches, PagePane } from './Pane';
import { RuleDetail } from './RuleDetail';
import { DetailLoading, ListLoading } from './RulesLoading';
import { SkillDetail } from './SkillDetail';
import { SkillList } from './SkillList';
import { SkillsProblem } from './SkillsProblem';

interface Props {
  ares: Ares;
  nav: Nav;
  isNarrow: boolean;
  backLabel?: string;
}

export function SkillsPage({ ares, nav, isNarrow, backLabel }: Props) {
  const { place, search, select, open, back } = nav;
  const { showSkills, scanning } = ares;
  const { value, error } = ares.skills;
  const { protection, account } = ares;
  const apps = ares.apps.value ?? [];
  const policy = ares.policy.value;
  const beam = useRef<HTMLSpanElement>(null);
  const beams = useRef<Animation[]>([]);
  useEffect(() => showSkills(), [showSkills]);

  const query = useDeferredValue(search ?? '').trim().toLowerCase();
  const all = value?.skills;
  // Skills without files, such as those that are built in, only have a rule.
  const withoutFiles = useMemo(() => {
    const names = new Set(all?.map(({ name }) => name));
    const entries = policy && all ? entriesOf(policy) : [];
    return inOrder(entries.filter(({ group, target }) => group === 'skills' && !names.has(target.name)));
  }, [all, policy]);
  const matches = useMemo(
    () => (query ? all?.filter(({ name }) => name.toLowerCase().includes(query)) : all) ?? [],
    [all, query],
  );
  const looks = useMemo(() => worstFirst(matches.filter(needsLook)), [matches]);
  const groups = useMemo(() => groupSkills(matches), [matches]);
  const rules = query ? withoutFiles.filter((entry) => entry.search.includes(query)) : withoutFiles;
  const hasMatches = matches.length > 0 || rules.length > 0;

  const chosen = all?.find(({ id }) => id === place.item);
  const chosenRule = withoutFiles.find(({ key }) => key === place.item);
  const first = looks[0] ?? groups.find(({ skills }) => skills.length > 0)?.skills[0];
  const toPick = !isNarrow && !chosen && !chosenRule ? first?.id : undefined;
  // Keeps the skill in view while its place in the list changes with an approval.
  useEffect(() => {
    if (toPick !== undefined) select(toPick, true);
  }, [toPick, select]);

  const page = { isNarrow, backLabel, onBack: back };
  const isNotIncluded = isLeftOut(account.value, 'skill_scanner');
  const offer = account.value?.settings;
  if (
    isNotIncluded &&
    offer?.paywall === 'on-locked-feature' &&
    offer.plans.length > 0 &&
    !account.dismissed.includes('skills')
  ) {
    return (
      <PagePane {...page} label="Skills">
        <Paywall
          ares={ares}
          title="Your plan doesn’t include skill checks"
          text="Ares AI looks inside your skills and checks new or changed ones before they start."
          note="Your other checks keep running."
          onClose={() => {
            account.dismiss('skills');
            setTimeout(focusHeading);
          }}
        />
      </PagePane>
    );
  }
  if (error !== undefined && !value) {
    if (isDamaged(error)) {
      return (
        <PagePane {...page} label="Skills">
          <SkillsProblem ares={ares} isPage />
        </PagePane>
      );
    }
    const isChecked = isActive(apps) && ares.skillChecks && coverage(apps, 'checkSkills') === 'all';
    return (
      <EmptyPage
        {...page}
        title="Can’t load your skills"
        text={`Nothing was changed.${isChecked ? ' Skills are still checked when they start.' : ''}`}
      >
        <p className="muted small">{error}</p>
        <FlpButton onClick={() => thenFocusHeading(ares.retrySkills())}>
          Try again
        </FlpButton>
      </EmptyPage>
    );
  }

  const isLoading = !value || (scanning && value.skills.length === 0);
  if (!isLoading && value.skills.length === 0 && withoutFiles.length === 0 && !value.licensed) {
    return (
      <EmptyPage
        {...page}
        title="Your skills aren’t checked"
        text={
          isNotIncluded
            ? 'Skill checks aren’t in your plan.'
            : 'Your license doesn’t allow checks right now. The list fills by itself when it does.'
        }
      >
        {null}
      </EmptyPage>
    );
  }
  if (!isLoading && value.skills.length === 0 && withoutFiles.length === 0) {
    return (
      <EmptyPage {...page} title="No skills yet" text="Skills that you install for your AI tools show up here.">
        <FlpButton onClick={() => void ares.scan()}>Check again</FlpButton>
      </EmptyPage>
    );
  }

  const skill = hasMatches ? (chosen ?? (isNarrow || chosenRule ? undefined : first)) : undefined;
  const rule = hasMatches ? chosenRule : undefined;
  const detail =
    value && skill ? (
      <DetailPane key={skill.id} label={visible(skill.name)}>
        <SkillDetail summary={skill} list={value} ares={ares} />
      </DetailPane>
    ) : (
      rule && (
        <DetailPane key={rule.key} label={rule.label}>
          <RuleDetail entry={rule} tools={[]} ares={ares} nav={nav} />
        </DetailPane>
      )
    );
  if (isNarrow && detail && !place.isPicked) return detail;

  const scan = () => {
    if (scanning) return;
    cancelAll(beams.current);
    if (beam.current && value?.licensed !== false && !reducedMotion()) beams.current = sweep(beam.current, '--scan');
    void ares.scan();
  };

  return (
    <>
      <ListPane
        nav={nav}
        title="Skills"
        isNarrow={isNarrow}
        hasTitle
        backLabel={backLabel}
        searchLabel="Search skills"
        action={
          <>
            <button
              type="button"
              className="icon-button"
              aria-label="Check again"
              title="Check again"
              aria-disabled={scanning || value?.licensed === false}
              data-key="scan"
              onClick={scan}
            >
              <Icon name="refresh" />
            </button>
            <Menu
              label="More"
              className="icon-button"
              placement="bottom-end"
              items={[{ value: 'settings', label: 'Skill settings' }]}
              onSelect={() => open({ page: 'settings', item: 'skills' })}
            >
              <Icon name="more" />
            </Menu>
          </>
        }
      >
        <div className="scanned" aria-busy={scanning}>
          <span className="beam" ref={beam} aria-hidden="true">
            <span />
          </span>
          <div role="status">
            {isNotIncluded && (
              <Notice isInfo title="Skill checks aren’t in your plan" text="Skills start without a check.">
                {offer?.canRenew && (
                  <FlpButton
                    size="s"
                    data-key="plans"
                    onClick={() =>
                      offer.plans.length > 0
                        ? open({ page: 'activity', item: 'plans' })
                        : void account.openRenewPage()
                    }
                  >
                    See plans
                  </FlpButton>
                )}
              </Notice>
            )}
            {value && !value.enabled && !isNotIncluded && (
              <Notice isOff title="Skill checks are off" text="Skills start without a check.">
                <FlpButton size="s" onClick={() => thenFocusHeading(ares.setSkillChecks(true))}>
                  Turn on
                </FlpButton>
              </Notice>
            )}
            {value?.enabled && ares.apps.value && !isActive(apps) && (
              <Notice
                isOff={protection.state === 'off'}
                title={protection.title}
                text={`Skills ${protection.isUnsure ? 'may not be' : 'aren’t'} checked when they start right now.`}
              />
            )}
            {query && (
              <span className="sr-only">{count(matches.length + rules.length, 'match', 'matches')}</span>
            )}
          </div>
          {isLoading ? (
            <ListLoading label="Checking your skills" />
          ) : (
            <>
              {scanning && <p className="muted small list-note">Checking your skills</p>}
              {hasMatches ? (
                <SkillList
                  looks={looks}
                  groups={groups}
                  rules={rules}
                  note={skillNote(apps)}
                  canApprove={!isNotIncluded}
                  skills={value.skills}
                  selected={isNarrow ? undefined : (skill?.id ?? rule?.key)}
                  isSearching={query !== ''}
                  isScanning={scanning}
                  onOpen={(item) =>
                    isNarrow ? open({ ...place, item, isPicked: false }) : select(item)
                  }
                  onApprove={(items) => thenFocusHeading(ares.approve(items))}
                />
              ) : (
                <NoMatches />
              )}
            </>
          )}
        </div>
      </ListPane>
      {!isNarrow && (detail ?? <DetailPane label="Skill">{isLoading && <DetailLoading />}</DetailPane>)}
    </>
  );
}
