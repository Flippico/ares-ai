// Durations and curves live in app.css.
const token = (name: string) =>
  getComputedStyle(document.documentElement).getPropertyValue(name).trim();

// The CSS minifier may turn 700ms into .7s.
export function ms(name: string) {
  const value = token(name);
  return parseFloat(value) * (value.endsWith('ms') ? 1 : 1000);
}

export const reducedMotion = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

export const wait = (duration: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, duration));

export const cancelAll = (animations: Animation[]) => animations.forEach((each) => each.cancel());

export const fade = (element: Element, from: number, to: number, duration: string) =>
  element.animate([{ opacity: from }, { opacity: to }], {
    duration: ms(duration),
    easing: 'ease',
    fill: to === 0 ? 'forwards' : 'none',
  });

// One full turn, however fast the answer comes, so that a click always shows.
export function turn(element: Element | null) {
  if (!element || reducedMotion()) return;
  cancelAll(element.getAnimations());
  element.animate([{ transform: 'rotate(0)' }, { transform: 'rotate(1turn)' }], {
    duration: ms('--turn'),
    easing: token('--ease-in-out'),
  });
}

const sweepTiming = (duration: string) => ({
  duration: ms(duration),
  easing: token('--ease-in-out'),
});

// The beam element stays put and clips. Its child, as wide as the beam's whole path, moves.
export const sweep = (beam: HTMLElement, duration: string) =>
  [...beam.children].flatMap((line) => [
    line.animate(
      [{ transform: 'translateX(0)' }, { transform: 'translateX(100%)' }],
      sweepTiming(duration),
    ),
    line.animate(
      [{ opacity: 0 }, { opacity: 1, offset: 0.12 }, { opacity: 1, offset: 0.88 }, { opacity: 0 }],
      { duration: ms(duration) },
    ),
  ]);

// Uncovers what lies under `cover`, exactly where the beam is.
export function wipe(cover: HTMLElement, beam: HTMLElement, duration: string) {
  const start = beam.getBoundingClientRect().left - cover.getBoundingClientRect().left;
  return cover.animate(
    [
      { clipPath: `inset(0 0 0 ${start}px)` },
      { clipPath: `inset(0 0 0 ${start + beam.offsetWidth}px)` },
    ],
    { ...sweepTiming(duration), fill: 'forwards' },
  );
}

const CLIP = 'inset(-0.5rem)';

// Opens room for the added rows. Returns the running animations, to be passed in next time.
export function makeRoom(
  frame: HTMLElement,
  list: HTMLElement,
  added: HTMLElement[],
  heightBefore: number,
  running: Animation[],
) {
  added.forEach((row) => fade(row, 0, 1, '--enter'));
  const shift = new DOMMatrixReadOnly(getComputedStyle(list).transform).m42;
  cancelAll(running);
  const height = frame.getBoundingClientRect().height;
  if (reducedMotion() || !height || !heightBefore) return [];

  added.forEach((row) =>
    row.animate([{ opacity: 1 }, { opacity: 1, offset: 0.3 }, { opacity: 0 }], {
      duration: ms('--tint'),
      easing: 'ease',
      pseudoElement: '::before',
    }),
  );
  const rows = [...list.children] as HTMLElement[];
  const room = rows.find((row) => !added.includes(row))?.offsetTop ?? list.offsetHeight;
  const timing = { duration: ms('--enter'), easing: token('--ease-out') };
  return [
    frame.animate(
      [
        { height: `${heightBefore}px`, clipPath: CLIP },
        { height: `${height}px`, clipPath: CLIP },
      ],
      timing,
    ),
    list.animate(
      [{ transform: `translateY(${shift - room}px)` }, { transform: 'translateY(0)' }],
      timing,
    ),
  ];
}
