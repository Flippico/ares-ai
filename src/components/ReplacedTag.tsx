import { formatNumber } from '../skills';
import { Badge } from './Badge';

// Marks what reached the AI with placeholders instead of the real values.
export const ReplacedTag = ({ number }: { number: number }) => (
  <Badge icon="lock" variant="accent">
    {formatNumber(number)} replaced
  </Badge>
);
