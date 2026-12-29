import { FlpButton } from '@flippico/design-system/button';
import { FlpInput } from '@flippico/design-system/input';
import { useEffect, useRef, useState } from 'react';

import type { KeyResult } from '../api';
import type { Ares } from '../useAres';
import { ConfirmDialog } from './Confirm';
import { FieldNote } from './FieldNote';
import { Frame } from './Frame';

const LENGTH = 20;
const problems: Record<Exclude<KeyResult['kind'], 'accepted' | 'replace-needed'>, string> = {
  refused: 'This key doesn’t work. Check it for typing mistakes.',
  'too-many': 'This key is used on as many Macs as it allows.',
  'sign-in-needed': 'Sign in again first, then enter the key.',
};

const isShort = (key: string) =>
  key.toUpperCase().replace(/^ARES/, '').replace(/[^A-Z0-9]/g, '').length < LENGTH;

interface Props {
  ares: Ares;
  // Missing when the key is needed to go on.
  onBack?: () => void;
  onDone: () => void;
}

export function LicenseKey({ ares, onBack, onDone }: Props) {
  const [key, setKey] = useState('');
  const [error, setError] = useState('');
  const [isBusy, setIsBusy] = useState(false);
  const [isReplacing, setIsReplacing] = useState(false);
  const input = useRef<HTMLElementTagNameMap['flp-input']>(null);
  const focus = () => void input.current?.updateComplete.then(() => input.current?.focus());
  // After the heading has had it.
  useEffect(() => {
    const later = setTimeout(focus);
    return () => clearTimeout(later);
  }, []);

  const fail = (text: string) => {
    setError(text);
    focus();
  };
  const send = async (replace: boolean) => {
    if (isBusy) return;
    if (isShort(key.trim())) {
      fail('This key is too short. It has four groups of five characters.');
      return;
    }
    setIsBusy(true);
    const answer = await ares.account.enterKey(key.trim(), replace);
    setIsBusy(false);
    if (answer.kind === 'accepted') {
      ares.announce('License key saved.');
      onDone();
    } else if (answer.kind === 'replace-needed') setIsReplacing(true);
    else fail(answer.kind ? problems[answer.kind] : answer.error);
  };

  return (
    <Frame
      title="Enter your license key"
      text={<p className="muted">You can find it in the message you got with your license.</p>}
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void send(false);
        }}
      >
        <FlpInput
          ref={input}
          className="key-field"
          label="License key"
          invalid={error !== ''}
          spellCheck="false"
          autoCapitalize="characters"
          autoCorrect="off"
          autocomplete="off"
          value={key}
          onInput={(event) => {
            setKey(event.currentTarget.value);
            setError('');
          }}
        >
          <FieldNote error={error} help="For example ARES-XXXXX-XXXXX-XXXXX-XXXXX" />
        </FlpInput>
        <span className="sr-only" role="status">
          {error}
        </span>
        <div className="first-action first-actions">
          <FlpButton size="l" type="submit" variant="primary" disabled={isBusy || !key.trim()}>
            Continue
          </FlpButton>
          {onBack && (
            <FlpButton size="l" variant="ghost" onClick={onBack}>
              Back
            </FlpButton>
          )}
        </div>
      </form>
      {isReplacing && (
        <ConfirmDialog
          title="Replace your license?"
          lines={['This account already has a license. The new one replaces it, and all your Macs move to it.']}
          confirm="Replace license"
          onConfirm={() => void send(true)}
          onClosed={() => setIsReplacing(false)}
        />
      )}
    </Frame>
  );
}
