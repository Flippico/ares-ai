import { FlpButton } from '@flippico/design-system/button';

import { describeDamage } from '../damage';
import { shortPath } from '../describe';
import { thenFocusHeading } from '../nav';
import type { Ares } from '../useAres';
import { Badge } from './Badge';

interface Props {
  ares: Ares;
  error: string;
  what: 'settings' | 'choices' | 'approvals';
  // The only heading of its page.
  isPage?: boolean;
}

export function Damaged({ ares, error, what, isPage = false }: Props) {
  const { title, text, reset, file } = describeDamage(error, what);
  const Heading = isPage ? 'h1' : 'h2';

  return (
    <article className="damaged">
      <Badge icon="warning" variant="warning" isAlone>
        Needs you
      </Badge>
      <Heading className="detail-title" data-heading={isPage ? 'page' : 'item'} tabIndex={-1}>
        {title}
      </Heading>
      <p className="muted lead">{text}</p>
      <section className="detail-section">
        <h2 className="section-title">Start again with safe settings</h2>
        <p>{reset}</p>
        <FlpButton
          className="section-action"
          variant="primary"
          onClick={() => thenFocusHeading(ares.reset())}
        >
          Use safe settings
        </FlpButton>
      </section>
      {file && (
        <div className="quiet-box file-box">
          <p className="muted small">File</p>
          <code className="small">{shortPath(file)}</code>
        </div>
      )}
    </article>
  );
}
