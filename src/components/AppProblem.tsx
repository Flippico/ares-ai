import { FlpBadge } from '@flippico/design-system/badge';
import { FlpButton } from '@flippico/design-system/button';

import type { App } from '../api';
import { problemText } from '../apps';
import type { Problem } from '../apps';
import { thenFocusHeading } from '../nav';
import type { Ares } from '../useAres';
import { Icon } from './Icon';

// Why an AI tool isn't protected, and what to do about it.
export function AppProblem({ app, problem, ares }: { app: App; problem: Problem; ares: Ares }) {
  const { badge, title, text, steps } = problemText(app, problem);
  const isRepair = problem === 'repair';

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
      <section className="detail-section">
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
          {problem !== 'unreadable' && (
            <FlpButton onClick={() => thenFocusHeading(ares.protect([app.id], false))}>
              Turn off for {app.name}
            </FlpButton>
          )}
        </div>
      </section>
    </article>
  );
}
