import { FlpButton } from '@flippico/design-system/button';

import type { Nav, Page } from '../nav';
import { pageTitles } from '../nav';
import type { Ares } from '../useAres';
import { BackButton, SearchButton } from './Pane';
import { Icon } from './Icon';
import { IconButton } from './IconButton';
import { Menu } from './Menu';

const pages: Page[] = ['activity', 'sessions', 'apps', 'skills', 'commands', 'files', 'services', 'tools', 'check', 'settings'];
const withoutSearch = new Set<Page>(['sessions', 'apps', 'check', 'settings']);

interface Props {
  ares: Ares;
  nav: Nav;
  backLabel: string;
  isOverview: boolean;
  needs?: number;
  reviews?: number;
  troubled?: number;
}

export function Toolbar({ ares, nav, backLabel, isOverview, needs = 0, reviews = 0, troubled = 0 }: Props) {
  const { place, previous, search, setSearch, select, open, home } = nav;
  const { state, label, shortLabel, isDamaged, isListed } = ares.protection;
  const words = label === 'On' || label === 'Off' ? `Protection is ${label.toLowerCase()}` : label;
  const text = isDamaged ? 'Needs you' : shortLabel ? shortLabel : isListed ? 'AI tool needs you' : words;
  const isItem = place.item !== undefined && !place.isPicked;
  const detail = (page: Page) => {
    if (page === 'activity' && needs > 0) return `${needs}`;
    if (page === 'apps' && troubled > 0) return `${troubled} ${troubled === 1 ? 'needs' : 'need'} you`;
    return page === 'skills' && reviews > 0 ? `${reviews} to review` : undefined;
  };

  const toggleSearch = () => {
    // The overview and a single item have nothing to search, so the list opens first.
    if (isOverview) open({ page: 'activity', history: true });
    else if (isItem) select(undefined);
    setSearch(search === undefined || isOverview || isItem ? '' : undefined);
  };

  return (
    <header className="toolbar" data-tauri-drag-region>
      {previous ? (
        <BackButton label={backLabel} onClick={nav.back} />
      ) : (
        <Menu
          className="view-menu"
          variant="ghost"
          items={pages.map((page) => ({
            value: page,
            label: pageTitles[page],
            detail: detail(page),
            isCurrent: page === place.page,
            group: page === 'skills' ? 'What AI may use' : undefined,
          }))}
          onSelect={(page) => nav.go(page as Page)}
        >
          {pageTitles[place.page]}
        </Menu>
      )}
      <span className="grow" data-tauri-drag-region />
      <FlpButton
        size="s"
        className="state-button"
        data-state={state}
        data-key="protection"
        onClick={() => (state === 'attention' ? home() : open({ page: 'settings' }))}
      >
        {state !== 'loading' && (
          <Icon slot="prefix" name={state === 'protected' ? 'check' : state === 'off' ? 'off' : 'warning'} />
        )}
        {text}
      </FlpButton>
      {!withoutSearch.has(place.page) && (
        <SearchButton isOpen={search !== undefined} onClick={toggleSearch} />
      )}
      <IconButton
        label="Settings"
        icon="settings"
        data-key="settings"
        aria-current={place.page === 'settings' ? 'page' : undefined}
        onClick={() => place.page !== 'settings' && open({ page: 'settings' })}
      />
    </header>
  );
}
