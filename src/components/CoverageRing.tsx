import type { CSSProperties } from 'react';

import type { Ability } from '../api';

interface Props {
  // Sorted, so that the ring reads as one arc. 'no' leaves a gap.
  answers: Ability[];
  isOn: boolean;
  // The check that the pointer is on.
  marked?: number;
}

export function CoverageRing({ answers, isOn, marked }: Props) {
  const full = answers.filter((answer) => answer === 'yes').length;
  const partly = answers.filter((answer) => answer === 'partly').length;
  const step = 360 / answers.length;
  return (
    <div
      className="ring"
      data-on={isOn}
      role="img"
      aria-label={
        isOn
          ? `${full} of ${answers.length} checks work fully, ${partly} with limits`
          : 'No check is running'
      }
    >
      <svg viewBox="0 0 100 100" aria-hidden="true">
        {answers.map((answer, index) => (
          <g
            // The place in the ring, so that a segment changes and isn't replaced.
            key={index}
            data-answer={answer}
            data-marked={marked === undefined ? undefined : marked === index}
            transform={`rotate(${index * step - 90} 50 50)`}
            style={{ '--index': index } as CSSProperties}
          >
            <circle className="ring-track" cx="50" cy="50" r="42" pathLength={360} strokeDasharray={`${step - 6} 360`} />
            <circle className="ring-fill" cx="50" cy="50" r="42" pathLength={360} strokeDasharray={`${step - 6} 360`} />
          </g>
        ))}
      </svg>
      <span className="ring-text" aria-hidden="true">
        <strong>{isOn ? full : 'Off'}</strong>
        {isOn && <span className="muted">of {answers.length} fully</span>}
      </span>
    </div>
  );
}
