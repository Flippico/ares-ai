import { useLayoutEffect, useRef, useState } from 'react';

// One line, and all of it on hover or keyboard focus. VoiceOver always reads the whole name.
export function LongName({ name }: { name: string }) {
  const element = useRef<HTMLElement>(null);
  const [isCut, setIsCut] = useState(false);
  useLayoutEffect(() => {
    const measure = () => {
      const { current } = element;
      if (current && document.activeElement !== current) setIsCut(current.scrollWidth > current.clientWidth);
    };
    measure();
    window.addEventListener('resize', measure);
    return () => window.removeEventListener('resize', measure);
  }, [name]);

  return (
    <bdi ref={element} className="one-line" title={isCut ? name : undefined} tabIndex={isCut ? 0 : undefined}>
      {name}
    </bdi>
  );
}
