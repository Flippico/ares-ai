import { FlpButton } from '@flippico/design-system/button';

import { featuresInWords, mayEnterKey } from '../account';
import type { Ares } from '../useAres';
import { Icon } from './Icon';

interface Props {
  ares: Ares;
  // Used when the service sends no text.
  title: string;
  text: string;
  note?: string;
  // Missing when the offer can't be closed.
  onClose?: () => void;
}

export function Paywall({ ares, title, text, note = '', onClose }: Props) {
  const { value, openRenewPage, enterKeyScreen } = ares.account;
  if (!value) return null;
  const { plans, text: own, canRenew } = value.settings;
  return (
    <article className="paywall">
      <h1 className="detail-title" data-heading="page" tabIndex={-1}>
        {own.title ?? title}
      </h1>
      <p className="muted lead">{own.description ?? text}</p>
      <ul className="plans" role="list">
        {plans.map(({ name, priceText, features, highlighted }) => (
          <li key={name} data-highlighted={highlighted}>
            <h2>{name}</h2>
            <p className="muted">{priceText}</p>
            <ul role="list">
              {featuresInWords(features).map((feature) => (
                <li key={feature}>
                  <Icon name="tick" />
                  {feature}
                </li>
              ))}
            </ul>
            {canRenew && (
              <FlpButton variant={highlighted ? 'primary' : 'default'} onClick={() => void openRenewPage()}>
                {own.button ?? `Choose ${name}`}
              </FlpButton>
            )}
          </li>
        ))}
      </ul>
      <div className="skill-actions">
        {mayEnterKey(value) && (
          <FlpButton onClick={() => enterKeyScreen(true)}>Enter a license key</FlpButton>
        )}
        {onClose && (
          <FlpButton variant="ghost" onClick={onClose}>
            Not now
          </FlpButton>
        )}
      </div>
      <p className="muted small kept-note">
        {note} {canRenew && 'Your browser opens to choose a plan, and Ares AI never asks for card details.'}
      </p>
    </article>
  );
}
