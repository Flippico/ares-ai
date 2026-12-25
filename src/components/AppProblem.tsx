import { FlpBadge } from '@flippico/design-system/badge';
import { FlpButton } from '@flippico/design-system/button';

import type { App } from '../api';
import { isAboutFile, problemText } from '../apps';
import type { Problem } from '../apps';
import { thenFocusHeading } from '../nav';
import type { Ares } from '../useAres';
import { Icon } from './Icon';

// Why an AI tool isn't protected, and what to do about it.
export function AppProblem({ app, problem, ares }: { app: App; problem: Problem; ares: Ares }) {
  const { badge, title, text, steps } = problemText(app, problem);
  const isRepair = problem === 'repair';
  const hasFile = isAboutFile(app, problem);

  return (
    <article>
      <FlpBadge className="needs-badge" variant="warning">
        <span className="badge-content">
          <Icon name="warning" />
          {badge}
        </span>
      </FlpBadge>
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        {title}
      </h2>
      <p className="muted lead">{text}</p>
      <section className={isRepair ? 'detail-section repair-section' : 'detail-section'}>
        {steps.length > 0 && (
          <>
            <h3>What to do</h3>
            <ol className="steps">
              {steps.map((step) => (
                <li key={step}>{step}</li>
              ))}
            </ol>
          </>
        )}
        <div className={steps.length > 0 ? 'step-actions' : 'skill-actions'}>
          {isRepair ? (
            <FlpButton variant="primary" onClick={() => thenFocusHeading(ares.protect([app.id], true))}>
              Repair
            </FlpButton>
          ) : (
            <FlpButton variant="primary" onClick={() => thenFocusHeading(ares.checkApp(app))}>
              Check again
            </FlpButton>
          )}
          {hasFile ? (
            <FlpButton onClick={() => void ares.showAppSettings(app.id)}>Show in Finder</FlpButton>
          ) : (
            <FlpButton onClick={() => thenFocusHeading(ares.protect([app.id], false))}>
              Turn off for {app.name}
            </FlpButton>
          )}
        </div>
        {isRepair && (
          <p className="muted kept-note">
            Repair adds only the Ares AI checks. Your other settings stay as they are.
          </p>
        )}
      </section>
      {hasFile && (
        <div className="quiet-box file-box">
          <p className="muted small">File</p>
          <code className="small">{app.settingsFile}</code>
        </div>
      )}
    </article>
  );
}
