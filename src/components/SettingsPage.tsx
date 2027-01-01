import { FlpButton } from '@flippico/design-system/button';
import type { ReactNode } from 'react';

import { hasAccount, isLeftOut, leftOutTexts } from '../account';
import type { Feature } from '../account';
import type { Account, App, Status } from '../api';
import { coverage, hidingNote, isActive, promptDifferences } from '../apps';
import type { Loaded } from '../loaded';
import type { Nav } from '../nav';
import { count } from '../skills';
import type { Ares } from '../useAres';
import { AccountSettings } from './AccountSettings';
import { Icon } from './Icon';
import { DetailPane, ListPane } from './Pane';
import { LoadProblem, PolicyProblem } from './PolicyProblem';
import { ProtectionCard } from './ProtectionCard';
import { DetailLoading } from './RulesLoading';
import { ReplaceSwitch } from './ReplaceSwitch';
import { SettingRow } from './SettingRow';
import { SkillMode } from './SkillMode';
import { SkillsProblem } from './SkillsProblem';
import { Version } from './Version';

const sections = [
  { id: 'account', title: 'Account', text: '' },
  { id: 'general', title: 'General', text: 'How Ares AI runs on this Mac.' },
  {
    id: 'prompts',
    title: 'Your prompts',
    text: 'each prompt before it goes to the AI.',
  },
  {
    id: 'files',
    title: 'Files and command output',
    text: 'what your AI tools read on this Mac.',
  },
  {
    id: 'messages',
    title: 'Messages between agents',
    text: 'AI agents can start helpers and write to them.',
  },
  { id: 'skills', title: 'Skills', text: 'What happens when a skill starts.' },
  {
    id: 'rules',
    title: 'Your rules',
    text: 'Rules for skills, commands, folders, services and other tools.',
  },
] as const;

const Box = ({ title, children }: { title: string; children: ReactNode }) => (
  <div className="quiet-box">
    <strong>{title}</strong>
    <p className="muted">{children}</p>
  </div>
);

const checksOf = (replaces: boolean) => [
  {
    title: 'Blocked when found',
    text: `${replaces ? 'Keys and passwords, hidden' : 'Hidden'} text, messages that pretend to come from you, and orders to send secrets away.`,
  },
  {
    title: 'Asks you first',
    text: 'Orders to ignore rules, hide something from you, or download and run a program. Only Claude Code, opencode and GitHub Copilot can ask. The other tools block the message.',
  },
  {
    title: 'Let through',
    text: `Messages that say you approved something. The agent is told that only you can approve. Also answers with an order, because the agent already has them, and personal data. ${
      replaces
        ? 'Keys and passwords in a message that arrives go through too, unless you block prompts with sensitive data.'
        : 'Keys and passwords go through too, and you get a warning.'
    }`,
  },
];

const MessageChecks = ({ apps, replaces }: { apps?: App[]; replaces: boolean }) => {
  const codex = apps?.some(({ id, found }) => id === 'codex' && found)
    ? ', and messages in Codex with most models'
    : '';
  const last = {
    title: 'Not checked',
    text: `Messages that an agent leaves in a file${codex}. AI tools shows what works in each tool.`,
  };
  return (
    <>
      <Box title="Ares AI can miss an order in normal words">
        It finds known patterns only. Your rules for commands, folders and connected services limit what a
        tricked agent can do.
      </Box>
      {[...checksOf(replaces), last].map(({ title, text }) => (
        <div className="setting-text" key={title}>
          <strong>{title}</strong>
          <p className="muted">{text}</p>
        </div>
      ))}
    </>
  );
};

function shown<T>({ value, error }: Loaded<T>, problem: ReactNode, content: (value: T) => ReactNode) {
  if (value !== undefined) return content(value);
  return error === undefined ? <DetailLoading /> : problem;
}

type SectionId = Exclude<(typeof sections)[number]['id'], 'account'>;

function Content({ id, ares }: { id: SectionId; ares: Ares }) {
  const { status, policy, skills, account } = ares;
  const isMissing = (feature: Feature) => isLeftOut(account.value, feature);
  const statusProblem = (
    <LoadProblem title="Can’t load your settings" error={status.error ?? ''} onRetry={ares.retryStatus} />
  );
  switch (id) {
    case 'general':
      return shown(
        account.startup,
        <LoadProblem
          title="Can’t load this setting"
          error={account.startup.error ?? ''}
          onRetry={account.refreshStartup}
        />,
        ({ atLogin }) => (
          <>
            <SettingRow
              title="Open Ares AI when you log in"
              help={
                isActive(ares.apps.value)
                  ? 'Your AI tools are checked even when Ares AI is closed.'
                  : 'When protection is on, your AI tools are checked even when Ares AI is closed.'
              }
              checked={atLogin}
              onChange={account.setAtLogin}
            />
            {hasAccount(account.value) ? (
              <Box title="Your license is renewed only while Ares AI is open">
                If Ares AI stays closed for more than 30 days, protection stops until you open it again.
              </Box>
            ) : (
              account.value && <p className="muted small kept-note">This version of Ares AI works without a license.</p>
            )}
          </>
        ),
      );
    case 'prompts':
      return shown(status, statusProblem, ({ blocking, replaces }) => (
        <>
          {!replaces ? (
            !isMissing('prompt_check') && (
              <Box title="You get a warning">
                A prompt with keys, passwords or personal data is still sent. Ares AI tells you what was in it. To block such prompts, first turn on “Replace sensitive data” under Files and command output.
              </Box>
            )
          ) : (
            <SettingRow
              title="Block prompts with sensitive data"
              help={
                isMissing('prompt_check') || isMissing('prompt_blocking')
                  ? 'Such a prompt is not sent.'
                  : 'Ares AI can’t change the text of a prompt, only stop it. When this is off, you get a warning, and the prompt is sent.'
              }
              checked={blocking}
              isLeftOut={isMissing('prompt_check') || isMissing('prompt_blocking')}
              onChange={ares.setBlocking}
            />
          )}
          {!isMissing('prompt_check') && (
            <>
              <Box title="Not checked">Images, and files you attach with @.</Box>
              {promptDifferences(ares.apps.value, ares.blocks).map(({ name, text }) => (
                <Box key={name} title={`Different in ${name}`}>
                  {text}
                </Box>
              ))}
            </>
          )}
        </>
      ));
    case 'files':
      return shown(status, statusProblem, ({ masking, realValues }) => (
        <>
          <SettingRow
            title="Check files and command output"
            help="You hear about keys, passwords and personal data that AI reads. When this is off, nothing is checked or replaced."
            checked={masking}
            isLeftOut={isMissing('masking')}
            onChange={ares.setMasking}
          />
          {masking && <ReplaceSwitch ares={ares} />}
          {!isMissing('masking') && (
            <>
              {ares.replaces && (
                <>
                  <Box title="What AI gets">
                    A note in square brackets that starts with “ares” and says what was there, such as a GitHub token.
                    The same value keeps its number in a conversation. AI can’t write a line with a placeholder into
                    your files, so your real value stays.
                  </Box>
                  {realValues > 0 && (
                    <Box title="NIP numbers that you called real">
                      {count(realValues, 'number is', 'numbers are')} replaced too. Ares AI keeps only a fingerprint of
                      each.{' '}
                      <FlpButton size="s" onClick={() => void ares.forgetRealValues()}>
                        Stop replacing them
                      </FlpButton>
                    </Box>
                  )}
                  <Box title="Not replaced">
                    What you type in a prompt, company tax numbers (NIP) unless you said that one is real, and in most
                    tools the output of failed commands. You still see them in Activity.
                  </Box>
                </>
              )}
              <Box title="Not checked">
                Output that is too large, and instruction files such as CLAUDE.md. {hidingNote(ares.apps.value)}
              </Box>
            </>
          )}
        </>
      ));
    case 'messages':
      return shown(status, statusProblem, ({ messages }) => (
        <>
          <SettingRow
            title="Check messages between agents"
            help="When this is off, these messages go through without a check."
            checked={messages}
            isLeftOut={isMissing('prompt_check')}
            onChange={ares.setMessages}
          />
          {!isMissing('prompt_check') && <MessageChecks apps={ares.apps.value} replaces={ares.replaces} />}
        </>
      ));
    case 'skills':
      return shown(skills, <SkillsProblem ares={ares} />, (value) => (
        <>
          <SettingRow
            title="Check skills when they start"
            help={`${isMissing('skill_scanner') ? '' : 'When this is off, skills start without a check. '}You still see what was found.`}
            checked={value.enabled}
            isLeftOut={isMissing('skill_scanner')}
            onChange={ares.setSkillChecks}
          />
          {!isMissing('skill_scanner') && (
            <SkillMode skills={value} apps={ares.apps.value} onMode={ares.setSkillMode} />
          )}
          {hasAccount(account.value) && (
            <SettingRow
              title="Count my approvals"
              help="Others see how many users approved a skill, once there are five. We see the number from the first one, but not who it was. Ares AI sends only the checksums of the skills you approved, also earlier ones. It never sends names or text. Turning this off takes them back."
              checked={value.shares === true}
              onChange={ares.setShareApprovals}
            />
          )}
        </>
      ));
    case 'rules':
      return shown(policy, <PolicyProblem ares={ares} />, ({ enabled }) => (
        <>
          <SettingRow
            title="Use my rules"
            help="When this is off, nothing is asked about or blocked by your rules."
            checked={enabled}
            onChange={ares.setRules}
          />
          <Box title="Ares AI only makes things stricter">
            Allowed still follows the tool’s own permissions.
          </Box>
        </>
      ));
  }
}

const featuresOf: Partial<Record<(typeof sections)[number]['id'], Feature[]>> = {
  prompts: ['prompt_check'],
  files: ['masking'],
  messages: ['prompt_check'],
  skills: ['skill_scanner'],
};

const FINDS = 'Ares AI finds keys and passwords in these messages, and some known tricks.';

// Says that something is checked only while it is.
function leadOf({ id, text }: (typeof sections)[number], status?: Status, apps?: App[], account?: Account) {
  const missing = featuresOf[id]?.find((feature) => isLeftOut(account, feature));
  if (id === 'messages') {
    if (missing) return `${text} Your plan doesn’t include checking these messages.`;
    if (!isActive(apps)) return `${text} When protection is on, ${FINDS}`;
    if (!status?.messages) return `${text} When this check is on, ${FINDS}`;
    return coverage(apps ?? [], 'checkMessages') === 'none'
      ? `${text} In the tools that you protect, Ares AI can’t read most of these messages.`
      : `${text} ${FINDS}`;
  }
  if (missing) return leftOutTexts[missing];
  if (id !== 'prompts' && id !== 'files') return text;
  if (!isActive(apps)) return `When protection is on, Ares AI checks ${text}`;
  if (coverage(apps ?? [], id === 'files' ? 'hideOutput' : 'checkPrompts') === 'none') return 'Not checked right now.';
  return id === 'files' && !status?.masking
    ? `When this is on, Ares AI checks ${text}`
    : `Ares AI checks ${text}`;
}

interface Props {
  ares: Ares;
  nav: Nav;
  isNarrow: boolean;
  backLabel?: string;
}

export function SettingsPage({ ares, nav, isNarrow, backLabel }: Props) {
  const { place, open, select, home } = nav;
  const visible = sections.filter(({ id }) => id !== 'account' || hasAccount(ares.account.value));
  const chosen = visible.find(({ id }) => id === place.item);
  const section = chosen ?? (isNarrow ? undefined : visible[0]);
  const detail = section && (
    <DetailPane key={section.id} label={section.title}>
      {section.id === 'account' ? (
        <AccountSettings ares={ares} nav={nav} />
      ) : (
        <>
          <h2 className="detail-title" data-heading="item" tabIndex={-1}>
            {section.title}
          </h2>
          <p className="muted lead">
            {leadOf(section, ares.status.value, ares.apps.value, ares.account.value)}
          </p>
          <Content id={section.id} ares={ares} />
        </>
      )}
    </DetailPane>
  );
  if (isNarrow && detail) return detail;

  return (
    <>
      <ListPane nav={nav} title="Settings" isNarrow={isNarrow} hasTitle backLabel={backLabel}>
        {isNarrow && <ProtectionCard ares={ares} onDetails={home} />}
        <ul className="setting-links" role="list" aria-label="Settings">
          {visible.map(({ id, title }) => (
            <li key={id}>
              <button
                type="button"
                className="row"
                data-key={`setting:${id}`}
                aria-current={id === section?.id ? 'true' : undefined}
                onClick={() => (isNarrow ? open({ ...place, item: id }) : select(id))}
              >
                <span className="grow">{title}</span>
                <Icon name="chevron" size={12} />
              </button>
            </li>
          ))}
        </ul>
        {isNarrow && <Version />}
      </ListPane>
      {detail}
    </>
  );
}
