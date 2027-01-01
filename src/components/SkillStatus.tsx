import type { SkillDetail } from '../api';
import { count, ratings, visible } from '../skills';
import { Badge } from './Badge';

const notes = {
  malicious: 'Don’t use this skill.',
  suspicious: 'Look at it closely before you use it.',
  safe: 'It starts without a question, unless you block new skills or have a rule for it.',
} as const;

function noteOf({ rating, trusted }: SkillDetail) {
  if (!rating) return 'This version isn’t on the list of Ares AI. Unknown doesn’t mean safe.';
  if (rating.level === 'safe' && !trusted) return 'What was found on your Mac still counts.';
  return notes[rating.level];
}

// What the service says about exactly this version, and the checksum that it was found by.
export function SkillStatus({ skill, shares }: { skill: SkillDetail; shares?: boolean }) {
  const { rating, checksum, approvedBy } = skill;
  if (checksum === null) return null;
  const status = rating && ratings[rating.level];
  return (
    <section className="detail-section skill-status">
      <h3>Status from Ares AI</h3>
      <Badge icon={status ? status.icon : 'info'} variant={status ? status.variant : 'neutral'}>
        {status ? status.label : 'Unknown'}
      </Badge>
      <p>
        {rating?.reason && `${visible(rating.reason)} `}
        {rating?.isFromAi && 'An AI review found this. No person has checked it yet. '}
        {noteOf(skill)}
      </p>
      {approvedBy ? (
        <p>
          <strong>{count(approvedBy, 'user', 'users')} approved this version.</strong> This is no proof that it is
          safe.
        </p>
      ) : null}
      {skill.state === 'approved' && shares !== undefined && (
        <p className="muted">
          {shares
            ? 'You approved it, and your approval counts for others too.'
            : 'You approved it on this Mac only. Your approval isn’t counted for others.'}
        </p>
      )}
      <p className="muted small">
        Checksum <code dir="ltr">{checksum}</code>
      </p>
    </section>
  );
}
