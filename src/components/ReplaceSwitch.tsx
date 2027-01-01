import { isLeftOut } from '../account';
import type { Nav } from '../nav';
import type { Ares } from '../useAres';
import { ReplacedValues } from './ReplacedValues';
import { SettingRow } from './SettingRow';
import { Switch } from './Switch';

// In the side menu, so that it is always in view. Without a license or a check, there is nothing to switch.
export function SideReplaceSwitch({ ares, nav }: { ares: Ares; nav: Nav }) {
  const isShown = ares.status.value?.masking && !ares.protection.isLocked && ares.protection.state !== 'off';
  if (!isShown || isLeftOut(ares.account.value, 'masking')) return null;
  return (
    <div className="side-switch">
      <div className="grow">
        <strong>Replace sensitive data</strong>
        <span className="row-detail" id="side-replace">
          {!ares.replaces ? (
            'AI gets real values'
          ) : ares.replaced?.total ? (
            <ReplacedValues ares={ares} nav={nav} id="side" />
          ) : (
            'AI gets placeholders'
          )}
        </span>
      </div>
      <Switch
        label="Replace sensitive data"
        describedBy="side-replace"
        checked={ares.replaces}
        onChange={ares.setReplaces}
      />
    </div>
  );
}

export function ReplaceSwitch({ ares }: { ares: Ares }) {
  return (
    <SettingRow
      title="Replace sensitive data"
      help={
        ares.replaces
          ? 'AI gets a placeholder instead of keys, passwords, card and account numbers and PESEL numbers that it reads.'
          : 'Off: AI gets the real values that it reads, and you get a warning.'
      }
      checked={ares.replaces}
      isLeftOut={isLeftOut(ares.account.value, 'masking')}
      onChange={ares.setReplaces}
    />
  );
}
