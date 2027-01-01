import { FlpButton } from '@flippico/design-system/button';
import { FlpModal } from '@flippico/design-system/modal';
import { useRef, useState } from 'react';

import { alertKey } from '../activity';
import { originOf } from '../alertText';
import type { Alert } from '../api';
import { namesOf } from '../apps';
import type { Nav } from '../nav';
import { count } from '../skills';
import type { Ares } from '../useAres';
import { shortTime } from '../when';
import { Pair } from './Pair';
import { ShowMore } from './ShowMore';

interface Props {
  ares: Ares;
  nav: Nav;
  // Two of these can be on one screen.
  id: string;
}

// The counter. A click lists the values behind it, each with what the AI got instead.
export function ReplacedValues({ ares, nav, id }: Props) {
  const [open, setOpen] = useState(false);
  // Until the dialog is gone, so that it doesn't close empty.
  const [isFilled, setIsFilled] = useState(false);
  const chosen = useRef<Alert>(undefined);
  const nameOf = namesOf(ares.apps.value);
  const total = ares.replaced?.total ?? 0;
  const alerts = ares.alerts.value?.filter(({ action }) => action === 'masked') ?? [];
  const missing = total - alerts.reduce((sum, { findings }) => sum + findings.length, 0);

  return (
    <>
      <FlpButton
        className="text-link"
        size="s"
        variant="text"
        data-key={`replaced:${id}`}
        aria-haspopup="dialog"
        onClick={() => {
          setIsFilled(true);
          setOpen(true);
        }}
      >
        {count(total, 'value', 'values')} replaced
      </FlpButton>
      <FlpModal
        className="replaced-dialog"
        open={open}
        label="Replaced values"
        onFlpRequestClose={() => setOpen(false)}
        onFlpAfterHide={() => {
          setIsFilled(false);
          const alert = chosen.current;
          chosen.current = undefined;
          // After the dialog has given focus back, because the page moves it on.
          if (alert) setTimeout(() => nav.open({ page: 'activity', item: alertKey(alert.id) }));
        }}
      >
        {isFilled && (
          <>
            <p className="muted replaced-note">
              AI got the placeholder on the right. Values are shown in short, because Ares AI doesn’t store them. For a
              file, Details can show the full value.
            </p>
            {alerts.length > 0 && (
              <ShowMore items={alerts} className="replaced-list" label="Replaced values, newest first">
                {(alert) => (
                  <li key={alert.id}>
                    <div className="grow">
                      {alert.findings.map((finding, index) => (
                        <Pair key={index} finding={finding} placeholder={alert.placeholders?.[index]} />
                      ))}
                      <span className="row-detail">
                        {[originOf(alert.source), nameOf(alert.app), alert.project, shortTime(alert.at)]
                          .filter(Boolean)
                          .join(' · ')}
                      </span>
                    </div>
                    <FlpButton
                      size="s"
                      onClick={() => {
                        chosen.current = alert;
                        setOpen(false);
                      }}
                    >
                      Details
                    </FlpButton>
                  </li>
                )}
              </ShowMore>
            )}
            {missing > 0 && (
              <p className="muted small">
                {count(missing, 'more replacement isn’t', 'more replacements aren’t')} listed. A value that was replaced
                again in the same place is listed once, and old or cleared history isn’t listed.
              </p>
            )}
          </>
        )}
      </FlpModal>
    </>
  );
}
