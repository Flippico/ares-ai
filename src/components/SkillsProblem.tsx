import { isDamaged } from '../damage';
import type { Ares } from '../useAres';
import { Damaged } from './Damaged';
import { LoadProblem } from './PolicyProblem';

// Shown in place of the skills when they can't be loaded.
export function SkillsProblem({ ares, isPage = false }: { ares: Ares; isPage?: boolean }) {
  const { error } = ares.skills;
  if (error === undefined) return null;
  if (isDamaged(error)) {
    const what = isDamaged(ares.status.error) ? 'settings' : 'approvals';
    return <Damaged ares={ares} error={error} what={what} isPage={isPage} />;
  }
  return <LoadProblem title="Can’t load your skills" error={error} onRetry={ares.retrySkills} />;
}
