import gsap from 'gsap';
import { CustomEase } from 'gsap/CustomEase';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import Lenis from 'lenis';

gsap.registerPlugin(ScrollTrigger, CustomEase);
// The two curves of the brand, the same as in tokens.css.
CustomEase.create('door', '0.76,0,0.24,1');
CustomEase.create('land', '0.16,1,0.3,1');

export const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
export const wide = '(min-width: 901px) and (prefers-reduced-motion: no-preference)';
export const moving = '(prefers-reduced-motion: no-preference)';

export const lenis = calm ? null : new Lenis({ lerp: 0.12, anchors: { offset: 0 } });
if (lenis) {
  lenis.on('scroll', ScrollTrigger.update);
  gsap.ticker.add((time) => lenis.raf(time * 1000));
  gsap.ticker.lagSmoothing(0);
}

/** Calls `run` once, when the block gets close to the screen. */
export function whenNear(element: Element, run: () => void, margin = '60%') {
  const observer = new IntersectionObserver((entries) => {
    if (!entries.some((e) => e.isIntersecting)) return;
    observer.disconnect();
    run();
  }, { rootMargin: margin });
  observer.observe(element);
}

export { gsap, ScrollTrigger };
