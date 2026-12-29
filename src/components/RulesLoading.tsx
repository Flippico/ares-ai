import { FlpSkeleton } from '@flippico/design-system/skeleton';

const rows: [number, number][] = [
  [80, 190],
  [117, 167],
  [154, 144],
  [101, 181],
  [138, 158],
  [85, 135],
  [122, 172],
];

const Bar = ({ width, height }: { width: number; height: number }) => (
  <FlpSkeleton variant="block" style={{ width: `${width / 16}rem`, height: `${height / 16}rem` }} />
);

export function ListLoading({ label }: { label: string }) {
  return (
    <>
      <h2 className="list-label" role="status">
        {label}
      </h2>
      <div className="loading-rows" aria-hidden="true">
        {rows.map(([title, detail]) => (
          <div key={title}>
            <Bar width={title} height={12} />
            <Bar width={detail} height={10} />
          </div>
        ))}
      </div>
    </>
  );
}

export function DetailLoading() {
  return (
    <div className="loading-detail" aria-hidden="true">
      <Bar width={140} height={24} />
      <Bar width={280} height={12} />
      <Bar width={400} height={12} />
    </div>
  );
}
