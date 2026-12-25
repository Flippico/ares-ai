import { FlpButton } from '@flippico/design-system/button';

import type { App } from '../api';
import { thenFocusHeading } from '../nav';
import type { Ares } from '../useAres';
import { Icon } from './Icon';

const FILE = '/Library/Application Support/GitHubCopilot/managed-settings.json';

// Protection was on when the company made its rule. The user can't change that, so it is no warning.
export function CompanyHooks({ app: { id, name }, app, ares }: { app: App; ares: Ares }) {
  return (
    <article>
      <span className="pill account-state" data-state="off">
        <Icon name="off" />
        Not protected
      </span>
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        Your company manages the hooks
      </h2>
      <p className="muted lead">
        It allows only its own hooks in {name}. Ares AI needs hooks for its checks, so nothing is checked
        there.
      </p>
      <section className="detail-section">
        <h3>What to do</h3>
        <p>
          You can’t change this in Ares AI. If you want it to check {name}, ask your company to allow its
          hooks.
        </p>
        <div className="company-actions">
          <FlpButton variant="primary" onClick={() => thenFocusHeading(ares.checkApp(app))}>
            Check again
          </FlpButton>
          <FlpButton onClick={() => void ares.showAppSettings(id)}>Show in Finder</FlpButton>
          <FlpButton onClick={() => thenFocusHeading(ares.protect([id], false))}>
            Turn off for {name}
          </FlpButton>
        </div>
      </section>
      <div className="quiet-box file-box">
        <p className="muted small">File</p>
        <code className="small">{FILE}</code>
      </div>
    </article>
  );
}
