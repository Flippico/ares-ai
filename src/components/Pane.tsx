import { FlpInput } from '@flippico/design-system/input';
import { useEffect, useRef } from 'react';
import type { KeyboardEvent, ReactNode } from 'react';

import type { Nav } from '../nav';
import { Icon } from './Icon';

export function BackButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button type="button" className="back" aria-label={`Back to ${label}`} onClick={onClick}>
      <Icon name="back" size={12} />
      {label}
    </button>
  );
}

export function SearchButton({ isOpen, onClick }: { isOpen: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      className="icon-button"
      aria-label="Search"
      title="Search"
      aria-expanded={isOpen}
      data-key="search"
      onClick={onClick}
    >
      <Icon name="search" />
    </button>
  );
}

function SearchField({ nav: { search, setSearch }, label }: { nav: Nav; label: string }) {
  const input = useRef<HTMLElementTagNameMap['flp-input']>(null);
  useEffect(() => {
    void input.current?.updateComplete.then(() => input.current?.focus());
  }, []);

  return (
    <div
      className="search"
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return;
        event.preventDefault();
        if (search) {
          setSearch('');
          return;
        }
        setSearch(undefined);
        document.querySelector<HTMLElement>('[data-key="search"]')?.focus();
      }}
    >
      <FlpInput
        ref={input}
        filled
        type="search"
        aria-label={label}
        placeholder={label}
        spellCheck="false"
        autoCorrect="off"
        value={search ?? ''}
        onInput={(event) => setSearch(event.currentTarget.value)}
      >
        <span slot="prefix">
          <Icon name="search" size={12} />
        </span>
      </FlpInput>
    </div>
  );
}

export function NoMatches() {
  return (
    <div className="list-note no-matches">
      <strong>No matches</strong>
      <p className="muted small">Try another name.</p>
    </div>
  );
}

function moveInList(event: KeyboardEvent<HTMLElement>) {
  const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>('.row')];
  const index = rows.indexOf(document.activeElement as HTMLElement);
  if (step === 0 || index < 0) return;
  event.preventDefault();
  rows[index + step]?.focus();
}

interface Props {
  nav: Nav;
  title: string;
  // In the small window the toolbar holds the title, the way back and the search.
  isNarrow: boolean;
  // A page of its own shows its title in the small window as well.
  hasTitle?: boolean;
  backLabel?: string;
  // A list without it can't be searched.
  searchLabel?: string;
  action?: ReactNode;
  children: ReactNode;
}

export function ListPane(props: Props) {
  const { nav, title, isNarrow, hasTitle, backLabel, searchLabel, action, children } = props;
  const { search, setSearch, back } = nav;
  const isBeside = !isNarrow && backLabel === undefined;
  const heading = (className?: string) => (
    <h1
      className={className}
      data-heading="page"
      tabIndex={-1}
      data-tauri-drag-region={isNarrow ? undefined : true}
    >
      {title}
    </h1>
  );

  return (
    <section className={`pane list-pane ${hasTitle ? 'titled' : ''}`} aria-label={title} onKeyDown={moveInList}>
      {!isNarrow && (
        <header className="pane-head" data-tauri-drag-region>
          {isBeside ? heading('grow') : <BackButton label={backLabel ?? ''} onClick={back} />}
          {!isBeside && <span className="grow" data-tauri-drag-region />}
          {searchLabel && (
            <SearchButton
              isOpen={search !== undefined}
              onClick={() => setSearch(search === undefined ? '' : undefined)}
            />
          )}
          {action}
        </header>
      )}
      {!isNarrow && !isBeside && heading('list-title')}
      {isNarrow &&
        (hasTitle ? (
          <div className="narrow-title">
            {heading('grow')}
            {action}
          </div>
        ) : (
          heading('sr-only')
        ))}
      {search !== undefined && searchLabel && <SearchField nav={nav} label={searchLabel} />}
      {children}
    </section>
  );
}

export function DetailPane({ label, children }: { label: string; children: ReactNode }) {
  return (
    <section className="pane detail-pane" aria-label={label}>
      <div className="drag-strip" data-tauri-drag-region />
      <div className="detail">{children}</div>
    </section>
  );
}

interface PageProps {
  label: string;
  isNarrow: boolean;
  backLabel?: string;
  onBack: () => void;
  className?: string;
  children: ReactNode;
}

// A page without a list.
export function PagePane({ label, isNarrow, backLabel, onBack, className = '', children }: PageProps) {
  return (
    <section className={`pane page-pane ${className}`} aria-label={label}>
      {!isNarrow && (
        <header className="page-head" data-tauri-drag-region>
          {backLabel && <BackButton label={backLabel} onClick={onBack} />}
        </header>
      )}
      {children}
    </section>
  );
}

interface EmptyProps extends Omit<PageProps, 'className' | 'label'> {
  title: string;
  text: string;
}

export function EmptyPage({ title, text, children, ...page }: EmptyProps) {
  return (
    <PagePane {...page} label={title} className="empty-page">
      <div className="empty-text">
        <h1 data-heading="page" tabIndex={-1}>
          {title}
        </h1>
        <p className="muted">{text}</p>
        {children}
      </div>
    </PagePane>
  );
}
