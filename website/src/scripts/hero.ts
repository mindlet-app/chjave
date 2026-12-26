import type { createVault } from '~/lib/three/vault';
import { ScrollTrigger, calm, gsap, lenis, moving } from './motion';

const root = document.documentElement;
const $ = <T extends HTMLElement>(s: string) => document.querySelector<T>(s)!;

type Vault = ReturnType<typeof createVault>;

// The window at rest, at the end of the corridor. The vanishing point of the 3D is right behind it.
const REST = innerWidth <= 900 ? { y: -0.29, scale: 0.8 } : { y: -0.17, scale: 0.42 };

export async function startHero() {
  const host = $('[data-vault]');
  const gate = $('[data-gate]');
  const shot = $('[data-shot]');
  const lines = document.querySelectorAll('.hero__line > span');
  const row = $('.hero__row');
  const playing = root.classList.contains('intro');
  if (playing) lenis?.stop();

  const [{ getStage }, { createVault }] = await Promise.all([import('~/lib/three/stage'), import('~/lib/three/vault')]);
  const stage = getStage();
  const vault = stage ? createVault(host, () => stage.drift) : null;

  const settle = () => {
    if (vault) Object.assign(vault.state, { built: 1, turn: 1, open: 1, dive: 1, lift: calm ? 0 : -REST.y });
  };
  const free = () => {
    clearTimeout((window as { introGuard?: number }).introGuard);
    root.classList.remove('intro');
    try { sessionStorage.setItem('key-turned', '1'); } catch { /* private browsing */ }
    lenis?.start();
    ScrollTrigger.refresh();
  };

  if (!vault || calm || !playing) {
    settle();
    free();
    if (vault) stage!.add(vault.view);
    if (!calm) scrollThrough(vault, shot);
    return;
  }

  stage!.add(vault.view);
  gate.classList.add('live');

  // The real loading moves the key forward, never faster than the eye can follow.
  const waits = [document.fonts.ready, shot.querySelector('img')!.decode().catch(() => {})];
  const goal = { value: 0.35 };
  waits.forEach((w) => w.then(() => (goal.value += 0.65 / waits.length)));
  await new Promise<void>((done) => {
    const begun = performance.now();
    const step = () => {
      const paced = Math.min((performance.now() - begun) / 1700, 1);
      const target = Math.min(paced, goal.value);
      vault.state.built += (target - vault.state.built) * 0.2;
      if (vault.state.built > 0.985 || !root.classList.contains('intro')) {
        gsap.ticker.remove(step);
        vault.state.built = 1;
        done();
      }
    };
    gsap.ticker.add(step);
  });

  const s = vault.state;
  gsap.set(lines, { yPercent: 112 });
  gsap.set(row, { autoAlpha: 0, y: 24 });
  gsap.set(shot, { y: () => innerHeight * REST.y, scale: 0.02, autoAlpha: 0 });

  const intro = gsap.timeline({ onComplete: () => scrollThrough(vault, shot) });
  intro
    .to(s, { turn: 1, duration: 1.25, ease: 'door' }, 0)
    .to(s, { open: 1, duration: 0.85, ease: 'door' }, 1.4)
    .to(s, { dive: 1, duration: 1.6, ease: 'power3.inOut' }, 1.7)
    .to(s, { lift: -REST.y, duration: 1.1, ease: 'power2.inOut' }, 2.2)
    .add(free, 2.6)
    .set(shot, { autoAlpha: 1 }, 2.6)
    .to(shot, { scale: REST.scale, duration: 1.4, ease: 'land' }, 2.6)
    .to(lines, { yPercent: 0, duration: 1.1, ease: 'land', stagger: 0.08 }, 2.7)
    .to(row, { autoAlpha: 1, y: 0, duration: 0.9, ease: 'land' }, 2.95);
  $('[data-skip]').addEventListener('click', () => intro.progress(1), { once: true });
}

/** The top of the page on scroll: down the corridor to the window, then the light comes up. */
function scrollThrough(vault: Vault | null, shot: HTMLElement) {
  gsap.matchMedia().add(moving, () => {
    const from = { y: () => innerHeight * REST.y, scale: REST.scale };
    gsap.set(shot, { autoAlpha: 1 });
    const line = gsap.timeline({
      defaults: { ease: 'none' },
      scrollTrigger: { trigger: '[data-hero]', start: 'top top', end: 'bottom bottom', scrub: 0.6, invalidateOnRefresh: true },
    });
    line
      .fromTo(shot, from, { y: 0, scale: 1, duration: 0.42, ease: 'power2.inOut' }, 0)
      .to('[data-copy]', { yPercent: 60, autoAlpha: 0, duration: 0.2, ease: 'power1.in' }, 0.02)
      .fromTo('[data-light]', { clipPath: 'inset(0 100% 0 0)' }, { clipPath: 'inset(0 0% 0 0)', duration: 0.34, ease: 'power1.inOut' }, 0.54)
      .to({}, { duration: 0.12 }, 0.88);
    if (vault) {
      line
        .to(vault.state, { travel: 5, align: 1, duration: 0.56, ease: 'power1.inOut' }, 0)
        .fromTo(vault.state, { lift: -REST.y }, { lift: 0, duration: 0.42, ease: 'power2.inOut' }, 0);
    }
  });
}

export function replayIntro() {
  try { sessionStorage.removeItem('key-turned'); } catch { /* private browsing */ }
  history.replaceState(null, '', location.pathname);
  scrollTo(0, 0);
  location.reload();
}
