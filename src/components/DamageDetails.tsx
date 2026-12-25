import type { Damage } from '../damage';

export function DamageDetails({ more, file }: Pick<Damage, 'more' | 'file'>) {
  return (
    <div className="damage muted">
      {more.map((paragraph) => (
        <p key={paragraph}>{paragraph}</p>
      ))}
      {file && (
        <p>
          File: <code>{file}</code>
        </p>
      )}
    </div>
  );
}
