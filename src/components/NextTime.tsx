import { FlpButton } from '@flippico/design-system/button';

import { isLeftOut } from '../account';
import type { Alert } from '../api';
import type { Ares } from '../useAres';
import { Icon } from './Icon';

interface Props {
  alert: Alert;
  ares: Ares;
  // Missing while it isn't saved yet. False: a NIP number that Ares AI couldn't find again.
  isKnown?: boolean;
}

// What happens to a real value from now on.
export function NextTime({ alert, ares, isKnown }: Props) {
  const isOne = alert.findings.length === 1;
  const it = isOne ? 'it' : 'them';
  const isIncluded = !isLeftOut(ares.account.value, 'masking');
  const isReplaced = ares.replaces && isKnown === true;
  return (
    <div className="next-time" data-on={isReplaced} role="status">
      <Icon name={isReplaced ? 'lock' : 'warning-outline'} />
      <div className="grow">
        {isReplaced ? (
          <>
            <strong>
              From now on, Ares AI replaces {isOne ? 'this value' : 'these values'} automatically
            </strong>
            <p>
              When an AI tool reads {it} in a file or in command output, it gets a placeholder. Ares AI can’t replace{' '}
              {it} in a prompt that you write, or in the output of a failed command.
            </p>
          </>
        ) : ares.replaces ? (
          <>
            <strong>{isKnown === false ? 'Ares AI can’t replace every value yet' : 'Saving…'}</strong>
            {isKnown === false && (
              <p>
                It doesn’t store values and can’t find a NIP number again. When an AI tool reads it the next time, say
                here again that it’s real.
              </p>
            )}
          </>
        ) : (
          <>
            <strong>The next time, the AI gets {isOne ? 'the real value' : 'the real values'} again</strong>
            <p>
              {isIncluded
                ? 'Ares AI only warns you now. Turn on “Replace sensitive data”, and AI tools get placeholders instead.'
                : 'Your license doesn’t include replacing sensitive data, so Ares AI only warns you.'}
            </p>
            {isIncluded && (
              <FlpButton size="s" onClick={() => void ares.setReplaces(true)}>
                Replace from now on
              </FlpButton>
            )}
          </>
        )}
      </div>
    </div>
  );
}
