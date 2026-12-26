// The notch. It says what was just copied, then counts down until it is cleared, as in the app.
import { calm, gsap } from './motion';

const DELAY = 45;
const island = document.querySelector<HTMLElement>('[data-island]')!;
const say = island.querySelector<HTMLElement>('.island__say')!;
const outline = island.querySelector<SVGPathElement>('.island__count path')!;
let running: gsap.core.Timeline | undefined;

const words = (strong: string, rest = '') => {
  const b = document.createElement('b');
  b.textContent = strong;
  say.replaceChildren(b, rest);
};

function close() {
  island.classList.remove('on');
  running = undefined;
}

/** An entry of the demo: it counts 45 seconds, then says it is cleared. `quiet`: the demo is playing by itself. */
export function announceEntry(name: string, quiet = false) {
  running?.kill();
  say.setAttribute('aria-live', quiet ? 'off' : 'polite');
  words(name, island.dataset.copied);
  island.classList.add('on');
  const left = { s: DELAY };
  if (quiet) gsap.delayedCall(5, () => { if (running === mine) { mine.kill(); close(); } });
  const mine = running = gsap.timeline()
    .set(outline, { strokeDashoffset: 0 })
    .to(outline, { strokeDashoffset: 1, duration: DELAY, ease: 'none' }, 0)
    .to(left, {
      s: 0, duration: DELAY - 1.8, ease: 'none', snap: 's',
      onUpdate: () => { say.textContent = island.dataset.clears!.replace('{s}', String(Math.max(left.s, 1))); },
      onStart: () => say.setAttribute('aria-live', 'off'),
    }, 1.8)
    .add(() => { say.textContent = island.dataset.cleared!; })
    .add(close, '+=1.6');
}

/** A real copy: a command, or a colour of the brand page. */
export function announceCopy(what?: string) {
  running?.kill();
  say.setAttribute('aria-live', 'polite');
  if (what) words(what, island.dataset.copied);
  else words(island.dataset.command!);
  island.classList.add('on');
  running = gsap.timeline().set(outline, { strokeDashoffset: 0 }).to(outline, { strokeDashoffset: 1, duration: 2.6, ease: 'none' }).add(close);
}

/** The square leaves its row on the right, goes up and enters the notch. Right angles only. */
export function courier(from: Element, exit: number, arrived: () => void) {
  if (calm) return arrived();
  const a = from.getBoundingClientRect();
  const b = island.getBoundingClientRect();
  const square = document.createElement('i');
  square.className = 'courier';
  document.body.append(square);
  gsap.timeline({ onComplete: () => { square.remove(); arrived(); } })
    .set(square, { x: a.left + a.width / 2 - 11, y: a.top + a.height / 2 - 11 })
    .to(square, { x: exit, duration: 0.36, ease: 'door' })
    .to(square, { y: 9, duration: 0.42, ease: 'door' })
    .to(square, { x: b.right - 11, duration: 0.42, ease: 'door' })
    .to(square, { scale: 0.7, duration: 0.1 }, '<0.3');
}
