import { createTurntable } from '~/lib/three/turntable';
import { getStage } from '~/lib/three/stage';
import { announceCopy } from './island';
import { calm, gsap } from './motion';
import { followBar, startRises, startWord } from './sections';

const host = document.querySelector<HTMLElement>('[data-key]')!;
const stage = getStage();
if (stage) {
  const { view, state } = createTurntable(host);
  stage.add(view);
  if (calm) {
    Object.assign(state, { built: 1, yaw: -0.7 });
    // Without continuous motion, it is redrawn only when the person turns the key.
    for (const event of ['pointermove', 'keydown'] as const) host.addEventListener(event, () => stage.wake());
  } else gsap.to(state, { built: 1, duration: 1.9, ease: 'power1.inOut', delay: 0.2 });
}

// The square leaves a trail: the gaps between the marks show the pace.
const ghosts = document.querySelector('[data-ghosts]')!;
const again = document.querySelector('[data-again]')!;
const ease = gsap.parseEase('door');
function leave() {
  gsap.killTweensOf(['[data-leave]', '[data-dot]']);
  gsap.fromTo('[data-leave]', { x: 0 }, { x: 25, duration: 1.4, ease: 'door' });
  const at = { t: 0 };
  gsap.to(at, { t: 1, duration: 1.4, ease: 'none', onUpdate: () => gsap.set('[data-dot]', { x: at.t, y: -ease(at.t) }) });
}
for (let i = 0; i <= 20; i++) {
  const mark = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
  for (const [name, value] of Object.entries({ x: 3 + 25 * ease(i / 20) + 0.9, y: 6.6, width: 0.2, height: 0.8 })) mark.setAttribute(name, String(value));
  ghosts.append(mark);
}
again.addEventListener('click', leave);

const drawing = document.querySelector('[data-draw]')!;
const watcher = new IntersectionObserver((entries) => entries.forEach((e) => {
  if (!e.isIntersecting) return;
  watcher.unobserve(e.target);
  if (e.target === drawing) drawing.classList.add('in');
  else if (!calm) leave();
}), { threshold: 0.35 });
watcher.observe(drawing);
watcher.observe(document.querySelector('.b-motion__stage')!);

document.querySelectorAll<HTMLElement>('[data-copy-text]').forEach((button) =>
  button.addEventListener('click', () => navigator.clipboard.writeText(button.dataset.copyText!).then(() => announceCopy(button.dataset.copyText))));
document.querySelector('[data-replay]')!.addEventListener('click', () => {
  try { sessionStorage.removeItem('key-turned'); } catch { /* private browsing */ }
  location.href = (document.querySelector('.island__logo') as HTMLAnchorElement).href;
});
startRises();
startWord();
followBar();
