import { FlpButton } from '@flippico/design-system/button';

import { mayEnterKey, problemTexts } from '../account';
import type { Gate } from '../account';
import type { Ares } from '../useAres';
import { longTimeInText } from '../when';
import { Confirm } from './Confirm';
import { Frame } from './Frame';
import { Icon } from './Icon';
import { LicenseKey } from './LicenseKey';

function SignIn({ ares }: { ares: Ares }) {
  const { value, signIn, enterKeyScreen } = ares.account;
  const problem = value?.refreshProblem;
  if (problem === 'offline') {
    return (
      <Frame
        title="Can’t reach Ares AI"
        text={<p className="muted">Check your internet connection and try again.</p>}
      >
        <div className="first-action first-actions">
          <FlpButton size="l" variant="primary" onClick={() => void signIn()}>
            Try again
          </FlpButton>
        </div>
      </Frame>
    );
  }
  return (
    <Frame
      title="Sign in to start"
      text={
        <p className="muted">
          {problem && `${problemTexts[problem]} `}Your browser opens. After you sign in, you come back
          here.
        </p>
      }
    >
      <div className="first-action first-actions">
        <FlpButton size="l" variant="primary" onClick={() => void signIn()}>
          Sign in
        </FlpButton>
        {value && mayEnterKey(value) && (
          <FlpButton size="l" variant="ghost" onClick={() => enterKeyScreen(true)}>
            I have a license key
          </FlpButton>
        )}
      </div>
      <div className="quiet-box first-box">
        <strong>Your prompts and files never leave your Mac through Ares AI</strong>
        <p className="muted">
          It contacts our server only for your account, your license, its settings and the list of known skills. It sends which skills you approved only if you turn that on.
        </p>
      </div>
    </Frame>
  );
}

function Waiting({ ares }: { ares: Ares }) {
  const { signIn, cancelSignIn } = ares.account;
  const again = async () => {
    if (await cancelSignIn()) await signIn();
  };
  return (
    <Frame
      title="Finish in your browser"
      text={<p className="muted">Ares AI continues by itself when you’re signed in.</p>}
    >
      <p className="muted first-action waiting" role="status">
        <Icon name="refresh" />
        Waiting for your browser
      </p>
      <div className="first-action first-actions">
        <FlpButton size="l" onClick={() => void again()}>
          Open the browser again
        </FlpButton>
        <FlpButton size="l" variant="ghost" onClick={() => void cancelSignIn()}>
          Cancel
        </FlpButton>
      </div>
    </Frame>
  );
}

function TooManyMacs({ ares }: { ares: Ares }) {
  const { value, removeMac, signOut } = ares.account;
  return (
    <Frame
      title="Your license is used on other Macs"
      text={
        <p className="muted">
          It’s already on the most Macs it allows. Remove one to use Ares AI here.
        </p>
      }
    >
      <ul className="found-rows first-rows" role="list">
        {value?.macs.map(({ number, name, lastContact }) => (
          <li key={number}>
            <div className="grow">
              <bdi>{name}</bdi>
              {lastContact !== null && (
                <p className="muted small">Last contact {longTimeInText(lastContact)}</p>
              )}
            </div>
            <Confirm
              size="s"
              label="Remove"
              title={`Remove ${name}?`}
              lines={['Protection stops on that Mac when it next connects. You can sign in there again later.']}
              confirm="Remove"
              onConfirm={() => void removeMac(number)}
            />
          </li>
        ))}
      </ul>
      <div className="first-action first-actions">
        <FlpButton size="l" onClick={() => void signOut(true)}>
          Sign out
        </FlpButton>
      </div>
    </Frame>
  );
}

export function AccountGate({ gate, ares }: { gate: Gate; ares: Ares }) {
  switch (gate) {
    case 'sign-in':
      return <SignIn ares={ares} />;
    case 'waiting':
      return <Waiting ares={ares} />;
    case 'macs':
      return <TooManyMacs ares={ares} />;
    case 'key':
      return <LicenseKey ares={ares} onDone={() => {}} />;
  }
}
