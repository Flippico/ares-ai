import type { ReactNode } from 'react';

import type { Item } from '../activity';
import { useEntering } from '../useEntering';
import { shortTime } from '../when';
import { Icon } from './Icon';

interface RowProps {
  id: string;
  isSelected: boolean;
  onOpen: (id: string) => void;
  icon?: ReactNode;
  title: ReactNode;
  detail: ReactNode;
  end?: ReactNode;
  action?: string;
}

export function Row({ id, isSelected, onOpen, icon, title, detail, end, action }: RowProps) {
  return (
    <li data-id={id} data-action={action}>
      <button
        type="button"
        className="row"
        data-key={id}
        aria-current={isSelected ? 'true' : undefined}
        onClick={() => onOpen(id)}
      >
        {icon}
        <span className="grow">
          <span className="row-line">
            <span className="row-title grow">{title}</span>
            {end}
          </span>
          <span className="row-detail">{detail}</span>
        </span>
      </button>
    </li>
  );
}

interface ItemsProps {
  // All items of this kind, and those that match the search.
  all: Item[];
  shown: Item[];
  label: string;
  selected?: string;
  onOpen: (id: string) => void;
}

export function Items({ all, shown, label, selected, onOpen }: ItemsProps) {
  const { frame, list } = useEntering(all);
  return (
    <div ref={frame}>
      <ul className="rows entries" role="list" aria-label={label} ref={list}>
        {shown.map(({ id, icon, title, detail, at, alert }) => (
          <Row
            key={id}
            id={id}
            isSelected={id === selected}
            onOpen={onOpen}
            icon={<Icon name={icon} />}
            title={title}
            detail={detail}
            end={at !== undefined && <time dateTime={new Date(at).toISOString()}>{shortTime(at)}</time>}
            action={alert?.action}
          />
        ))}
      </ul>
    </div>
  );
}
