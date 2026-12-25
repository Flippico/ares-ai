import { FlpButton } from '@flippico/design-system/button';
import { useState } from 'react';
import type { ReactNode } from 'react';

import { describeLicense, licenseActions, problemTexts } from '../account';
import type { Account } from '../api';
import { inWords, isOff } from '../apps';
import type { Nav } from '../nav';
import type { Ares } from '../useAres';
import { longTime, mediumDate } from '../when';
import { Confirm, ConfirmDialog } from './Confirm';
import { Facts } from './Facts';
import type { Fact } from './Facts';
import { Icon } from './Icon';
import { LicenseActions } from './LicenseActions';
import { RenameMac } from './RenameMac';

const Row = ({ title, text, children }: { title: string; text: string; children: ReactNode }) => (
  <div className="setting-row">
    <div className="grow">
      <strong>{title}</strong>
      <p className="muted">{text}</p>
    </div>
    {children}
  </div>
);

function licenseText({ decision, license }: Account) {
  if (!license) return undefined;
  if (decision === 'ended') return license.endsAt ? `Ended on ${mediumDate(license.endsAt)}` : 'Ended';
  if (decision === 'suspended') return 'Suspended';
  if (decision === 'not-started') return `Starts on ${mediumDate(license.startsAt)}`;
  if (decision === 'too-long-offline') return 'Not checked for too long';
  return license.endsAt ? `Active until ${mediumDate(license.endsAt)}` : 'Active';
}

function factsOf(account: Account, ares: Ares) {
  const { license, email, deviceName, lastRefresh, mayRun, state } = account;
  const facts: Fact[] = [];
  if (email && !mayRun) facts.push(['Signed in as', <bdi>{email}</bdi>]);
  if (license?.plan) facts.push(['Plan', license.plan]);
  const text = licenseText(account);
  if (text) facts.push(['License', text]);
  if (license?.keyHint) {
    facts.push([
      'License key',
      <span className="fact-action">
        <code aria-label={`Ends with ${license.keyHint}`}>ARES-…-{license.keyHint}</code>
        <FlpButton size="s" aria-label="Copy the license key" onClick={() => void ares.account.copyKey()}>
          Copy
        </FlpButton>
      </span>,
    ]);
  }
  if (deviceName && state === 'signed-in') {
    facts.push([
      'This Mac',
      <span className="fact-action">
        <bdi>{deviceName}</bdi>
        <RenameMac ares={ares} name={deviceName} />
      </span>,
    ]);
  }
  if (lastRefresh) facts.push(['Last contact', longTime(lastRefresh)]);
  return facts;
}

function SignOut({ ares }: { ares: Ares }) {
  const [isOffline, setIsOffline] = useState(false);
  const signOut = async (evenOffline: boolean) => {
    const kind = await ares.account.signOut(evenOffline);
    if (kind === 'not-reached') setIsOffline(true);
    else if (kind) ares.announce('Signed out.');
  };
  return (
    <Row title="Sign out" text="This Mac is removed from your license.">
      <Confirm
        label="Sign out"
        title="Sign out of Ares AI?"
        lines={['Protection stops on this Mac until you sign in again.']}
        notes={['Your AI tools keep working. Your rules, approvals and history are kept.']}
        confirm="Sign out"
        onConfirm={() => void signOut(false)}
      />
      {isOffline && (
        <ConfirmDialog
          title="Sign out only on this Mac?"
          lines={[
            'Ares AI can’t reach its server. You can sign out here, but this Mac still counts for your license until you remove it from your account.',
          ]}
          confirm="Sign out here"
          onConfirm={() => void signOut(true)}
          onClosed={() => setIsOffline(false)}
        />
      )}
    </Row>
  );
}

export function AccountSettings({ ares, nav }: { ares: Ares; nav: Nav }) {
  const { value: account } = ares.account;
  if (!account) return null;
  const { mayRun, email, state, refreshProblem } = account;
  const license = describeLicense(account);
  const names = (ares.apps.value ?? []).filter((app) => app.found && !isOff(app)).map(({ name }) => name);
  const facts = factsOf(account, ares);
  const signedIn = email ? `Signed in as ${email}` : 'This Mac is signed in.';

  return (
    <>
      {!mayRun && (
        <span className="pill account-state" data-state="off">
          <Icon name="off" />
          {license.label}
        </span>
      )}
      <h2 className="detail-title" data-heading="item" tabIndex={-1}>
        Account
      </h2>
      <p className="muted lead">{mayRun ? signedIn : `Protection is off. ${license.text}`}</p>
      {!mayRun && licenseActions(account).length > 0 && (
        <div className="skill-actions">
          <LicenseActions ares={ares} nav={nav} />
        </div>
      )}
      {facts.length > 0 && <Facts facts={facts} />}
      {mayRun && refreshProblem && (
        <p className="muted small action-note">Last try: {problemTexts[refreshProblem]}</p>
      )}
      {state !== 'signed-out' && <SignOut ares={ares} />}
      {names.length > 0 && (
        <Row title="Remove Ares AI from your AI tools" text="Takes the Ares AI checks out of their settings.">
          <Confirm
            label="Remove"
            title="Remove Ares AI from your AI tools?"
            lines={[
              `Ares AI takes its checks out of the settings of ${inWords(names)}. Nothing is checked after that.`,
            ]}
            notes={['Your AI tools keep working. Your rules, approvals and history are kept.']}
            confirm="Remove"
            onConfirm={() => void ares.removeAll().then((isDone) => isDone && nav.home())}
          />
        </Row>
      )}
    </>
  );
}
