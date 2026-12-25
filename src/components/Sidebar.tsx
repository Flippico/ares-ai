import type { Nav, Page } from '../nav';
import { pageTitles } from '../nav';
import { count } from '../skills';
import type { Ares } from '../useAres';
import { Mark } from './Icon';
import { ProtectionCard } from './ProtectionCard';

const uses: Page[] = ['skills', 'commands', 'files', 'services', 'tools'];
const others: Page[] = ['check', 'settings'];

interface Props {
  ares: Ares;
  nav: Nav;
  // Missing while they are not known.
  needs?: number;
  reviews?: number;
}

export function Sidebar({ ares, nav, needs = 0, reviews = 0 }: Props) {
  const current = nav.place.page === 'skill-rules' ? 'skills' : nav.place.page;
  const link = (page: Page) => (
    <li key={page}>
      <button
        type="button"
        className="nav-item"
        data-key={`nav:${page}`}
        aria-current={current === page ? 'page' : undefined}
        onClick={() => nav.go(page)}
      >
        <span className="grow">{pageTitles[page]}</span>
        {page === 'activity' && needs > 0 && (
          <span className="nav-badge">
            <span aria-hidden="true">{needs}</span>
            <span className="sr-only">, {count(needs, 'item needs you', 'items need you')}</span>
          </span>
        )}
        {page === 'skills' && reviews > 0 && <span className="muted small">{reviews} to review</span>}
      </button>
    </li>
  );

  return (
    <div className="sidebar" data-tauri-drag-region>
      <p className="brand" data-tauri-drag-region>
        <Mark />
        Ares AI
      </p>
      <ProtectionCard ares={ares} onDetails={() => nav.open({ page: 'settings' })} />
      <nav aria-label="Views">
        <ul role="list">{link('activity')}</ul>
        <h2 id="uses">What Claude may use</h2>
        <ul role="list" aria-labelledby="uses">
          {uses.map(link)}
        </ul>
        <ul role="list" className="nav-end">
          {others.map(link)}
        </ul>
      </nav>
    </div>
  );
}
