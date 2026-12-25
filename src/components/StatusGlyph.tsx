import type { ReactNode } from 'react';

export type GlyphState = 'loading' | 'protected' | 'attention' | 'off';

const shapes: Record<GlyphState, ReactNode> = {
  loading: <circle cx="12" cy="12" r="9" />,
  protected: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="m8 12.5 2.8 2.8L16 9.5" />
    </>
  ),
  attention: (
    <>
      <path d="M12 3.5 21.5 20h-19Z" />
      <path d="M12 10v4.5M12 17v.2" />
    </>
  ),
  off: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="m5.8 18.2 12.4-12.4" />
    </>
  ),
};

export function StatusGlyph({ state }: { state: GlyphState }) {
  return (
    <span className="glyph" data-state={state} aria-hidden="true">
      <svg
        viewBox="0 0 24 24"
        width="28"
        height="28"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.75"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        {shapes[state]}
      </svg>
    </span>
  );
}
