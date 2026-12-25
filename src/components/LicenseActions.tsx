import { FlpButton } from '@flippico/design-system/button';
import { useEffect, useRef, useState } from 'react';

import { licenseActions } from '../account';
import type { LicenseAction } from '../account';
import { thenFocusHeading } from '../nav';
import type { Nav } from '../nav';
import type { Ares } from '../useAres';

interface ConnectProps {
  ares: Ares;
  label: string;
  size?: 's' | 'm';
  onProblem: (text: string) => void;
}

export function ConnectButton({ ares, label, size = 'm', onProblem }: ConnectProps) {
  const [isBusy, setIsBusy] = useState(false);
  const button = useRef<HTMLElementTagNameMap['flp-button']>(null);
  const hasFailed = useRef(false);
  // A disabled button loses focus.
  useEffect(() => {
    if (isBusy || !hasFailed.current) return;
    hasFailed.current = false;
    void button.current?.updateComplete.then(() => button.current?.focus());
  }, [isBusy]);
  const connect = async () => {
    setIsBusy(true);
    onProblem('');
    const problem = await ares.account.connect();
    hasFailed.current = problem !== '';
    onProblem(problem);
    setIsBusy(false);
    return problem === '';
  };
  return (
    <FlpButton
      ref={button}
      size={size}
      variant="primary"
      disabled={isBusy}
      onClick={() => thenFocusHeading(connect())}
    >
      {label}
    </FlpButton>
  );
}

// What the user can do about the license. Shows only what is possible now.
export function LicenseActions({ ares, nav, size = 'm' }: { ares: Ares; nav: Nav; size?: 's' | 'm' }) {
  const [problem, setProblem] = useState('');
  const { value, openRenewPage, openSupportPage, signIn, enterKeyScreen } = ares.account;
  if (!value) return null;
  const run: Record<Exclude<LicenseAction, 'connect'>, () => void> = {
    renew: () => void openRenewPage(),
    support: () => void openSupportPage(),
    plans: () => nav.open({ page: 'activity', item: 'plans' }),
    'sign-in': () => void signIn(),
    key: () => enterKeyScreen(true),
  };
  return (
    <>
      {licenseActions(value).map(({ id, label }, index) =>
        id === 'connect' ? (
          <ConnectButton key={id} ares={ares} label={label} size={size} onProblem={setProblem} />
        ) : (
          <FlpButton
            key={id}
            size={size}
            variant={index === 0 ? 'primary' : 'default'}
            data-key={`license:${id}`}
            onClick={run[id]}
          >
            {label}
          </FlpButton>
        ),
      )}
      <p className="muted small connect-problem" role="status">
        {problem}
      </p>
    </>
  );
}
