import { ScrollTrigger, calm, gsap, moving, whenNear, wide } from './motion';

const $ = <T extends Element = HTMLElement>(s: string, from: ParentNode = document) => from.querySelector<T>(s)!;
const all = <T extends Element = HTMLElement>(s: string, from: ParentNode = document) => [...from.querySelectorAll<T>(s)];

/** The bar takes the ink of the block passing under it. */
export function followBar() {
  const bar = $('.bar');
  const blocks = all('[data-bar]');
  const light = document.querySelector('[data-light]');
  let block: HTMLElement | undefined;
  let last = scrollY;
  const read = () => {
    const under = blocks.findLast((b) => b.getBoundingClientRect().top <= 28);
    let theme = under?.dataset.bar ?? 'dark';
    if (light && under?.id === 'top' && !calm) theme = parseFloat(getComputedStyle(light).clipPath.split(' ')[1]) < 45 ? 'light' : 'dark';
    bar.dataset.theme = theme;
    if (under !== block) {
      block = under;
      bar.style.setProperty('--under', !under || under.id === 'top' ? 'transparent' : getComputedStyle(under).backgroundColor);
    }
    if (Math.abs(scrollY - last) > 4) {
      bar.classList.toggle('away', scrollY > last && scrollY > innerHeight * 0.4);
      last = scrollY;
    }
  };
  addEventListener('scroll', read, { passive: true });
  ScrollTrigger.addEventListener('refresh', read);
  read();
}

export function startRises() {
  const watcher = new IntersectionObserver((entries) => entries.forEach((e) => {
    if (!e.isIntersecting) return;
    e.target.classList.add('in');
    watcher.unobserve(e.target);
  }), { rootMargin: '0px 0px -12% 0px' });
  all('[data-rise]').forEach((el) => watcher.observe(el));
}

export function startSeams() {
  if (calm) return;
  for (const seam of all('[data-seam]')) {
    const cells = all('i', seam).filter((c) => c.offsetParent);
    const columns = getComputedStyle(seam).gridTemplateColumns.split(' ').length;
    const rows = cells.length / columns;
    // The bottom lights up before the top: the next world rises.
    const order = cells.map((_, i) => (rows - 1 - Math.floor(i / columns)) / rows + ((i * 7919) % 97) / 97 * 0.55);
    gsap.set(cells, { scale: 0 });
    const line = gsap.timeline({ scrollTrigger: { trigger: seam, start: 'top bottom', end: 'bottom 45%', scrub: 0.4 } });
    cells.forEach((cell, i) => line.to(cell, { scale: 1.02, duration: 0.35, ease: 'power2.out' }, order[i]));
  }
}

export function startDrawer() {
  const host = $('[data-drawer]');
  whenNear(host, async () => {
    const [{ getStage }, { createDrawer }] = await Promise.all([import('~/lib/three/stage'), import('~/lib/three/drawer')]);
    const stage = getStage();
    if (!stage) return;
    const { view, state } = createDrawer(host, $('[data-label]'));
    stage.add(view);
    if (calm) return void Object.assign(state, { order: 1.1, along: 0.3 });
    gsap.timeline({ defaults: { ease: 'none' }, scrollTrigger: { trigger: '[data-files]', start: 'top 85%', end: 'bottom bottom', scrub: 0.5 } })
      .to(state, { order: 1.05, duration: 0.42 }, 0)
      .to(state, { along: 1, duration: 0.86, ease: 'power1.inOut' }, 0.14);
  }, '100%');
}

export function startWall() {
  const wall = $('[data-wall]');
  const at = { x: 34, y: 42 };
  const write = () => {
    wall.style.setProperty('--x', `${at.x}%`);
    wall.style.setProperty('--y', `${at.y}%`);
  };
  const x = gsap.quickTo(at, 'x', { duration: 0.35, ease: 'power3', onUpdate: write });
  const y = gsap.quickTo(at, 'y', { duration: 0.35, ease: 'power3', onUpdate: write });
  let held = false;
  wall.addEventListener('pointermove', (e) => {
    held = true;
    const box = wall.getBoundingClientRect();
    x(((e.clientX - box.left) / box.width) * 100);
    y(((e.clientY - box.top) / box.height) * 100);
  });
  if (calm) return;
  // As long as nobody holds the key, it wanders with the scroll.
  ScrollTrigger.create({
    trigger: wall, start: 'top 90%', end: 'bottom 10%',
    onUpdate: ({ progress }) => {
      if (held) return;
      x(14 + progress * 72);
      y(50 + Math.sin(progress * Math.PI * 2) * 30);
    },
  });
}

export function startSharing() {
  const steps = all('.steps li');
  const space = { x: 15, y: 3, width: 2, height: 2 };
  const now = (i: number) => steps.forEach((s, n) => s.classList.toggle('now', n === i));
  if (calm) {
    gsap.set('.v-folder', { attr: space });
    gsap.set('.v-copy', { x: 12 });
    return;
  }
  gsap.matchMedia().add({ wide, narrow: '(max-width: 900px)' }, (context) => {
    const pinned = context.conditions!.wide;
    gsap.set('.v-frame, .v-link', { strokeDashoffset: 1 });
    gsap.set('.v-them', { x: 14, opacity: 0 });
    gsap.set('.v-names, .v-copy, .v-print, .v-space text', { opacity: 0 });
    now(0);
    const line = gsap.timeline({
      defaults: { ease: 'door' },
      scrollTrigger: pinned
        ? { trigger: '.sharing__stage', start: 'top top', end: '+=190%', pin: true, scrub: 0.6, onUpdate: ({ progress: p }) => now(p < 0.36 ? 0 : p < 0.66 ? 1 : 2) }
        : { trigger: '.vaults', start: 'top 75%', end: 'top 12%', scrub: 0.6, onUpdate: ({ progress: p }) => now(p < 0.36 ? 0 : p < 0.66 ? 1 : 2) },
    });
    line
      .to('.v-folder', { attr: space, duration: 1 }, 0.1)
      .to('.v-frame', { strokeDashoffset: 0, duration: 0.8 }, 0.6)
      .to('.v-space text', { opacity: 1, duration: 0.2 }, 1.2)
      .to('.v-them', { x: 0, opacity: 1, duration: 0.9 }, 1.5)
      .to('.v-link', { strokeDashoffset: 0, duration: 0.5 }, 2.2)
      .to('.v-names', { opacity: 1, duration: 0.2 }, 2.5)
      .to('.v-print', { opacity: 1, duration: 0.25, stagger: 0.3 }, 3.1)
      .set('.v-copy', { opacity: 1 }, 3.7)
      .to('.v-copy', { x: 12, duration: 0.9 }, 3.7)
      .to({}, { duration: 0.4 });
  });
  gsap.matchMedia().add(moving, () => {
    gsap.from('[data-lift]', { yPercent: 14, ease: 'none', scrollTrigger: { trigger: '.sharing__proof', start: 'top bottom', end: 'bottom bottom', scrub: 0.5 } });
  });
}

const type = (el: HTMLElement, text: string, speed = 0.035) => {
  const n = { i: 0 };
  return gsap.to(n, {
    i: text.length, duration: text.length * speed, ease: 'none', snap: 'i',
    onStart: () => el.classList.add('typing'),
    onUpdate: () => { el.textContent = text.slice(0, n.i); },
    onComplete: () => el.classList.remove('typing'),
  });
};

/** Each place plays its short scene once, when it arrives. */
const scenes: Record<string, (el: HTMLElement) => gsap.core.Timeline> = {
  signin(el) {
    const line = gsap.timeline({ delay: 0.5 });
    line.from($('.signin__keys', el), { yPercent: 40, autoAlpha: 0, duration: 0.5, ease: 'land' });
    all('kbd', el).forEach((k, i) => line.to(k, { background: '#B6AEEE', color: '#0B0C0F', duration: 0.05 }, 0.7 + i * 0.09).to(k, { clearProps: 'background,color', duration: 0.2 }, 1.3));
    line.to($('.door rect', el), { x: 5, duration: 0.5, ease: 'door' }, 1.2);
    all('[data-type]', el).forEach((b) => line.add(() => b.classList.add('full')).add(type(b, b.dataset.type!, 0.018)));
    return line;
  },
  term(el) {
    const line = gsap.timeline({ delay: 0.3 });
    for (const row of all('[data-cmd], [data-out]', el)) {
      const text = row.textContent!;
      row.textContent = '';
      row.style.visibility = 'hidden';
      line.add(() => { row.style.visibility = ''; });
      if ('cmd' in row.dataset) line.add(type(row, text)).to({}, { duration: 0.25 });
      else line.add(() => { row.textContent = text; }).to({}, { duration: 0.5 });
    }
    return line;
  },
  env(el) {
    const run = $('[data-cmd]', el);
    const text = run.textContent!;
    run.textContent = '';
    return gsap.timeline({ delay: 0.4 })
      .from(all('b', el), { backgroundSize: 0, backgroundColor: 'rgba(69,43,138,0)', color: '#0B0C0F', duration: 0.4, stagger: 0.18 })
      .add(type(run, text));
  },
  talk(el) {
    return gsap.timeline({ delay: 0.3 })
      .from(all('p', el), { autoAlpha: 0, y: 18, duration: 0.5, ease: 'land', stagger: 0.75 })
      .to($('.door rect', el), { x: 5, duration: 0.5, ease: 'door' }, 1.3);
  },
};

export function startPlaces() {
  if (calm) {
    all('[data-type]').forEach((b) => (b.textContent = b.dataset.type!));
    return;
  }
  const players = all('[data-play]').map((el) => ({ el, line: scenes[el.dataset.play!](el).pause(0) }));
  const watcher = new IntersectionObserver((entries) => entries.forEach((e) => {
    if (!e.isIntersecting) return;
    players.find((p) => p.el === e.target)?.line.play();
    watcher.unobserve(e.target);
  }), { threshold: 0.6 });
  players.forEach((p) => watcher.observe(p.el));

  gsap.matchMedia().add(wide, () => {
    const track = $('[data-track]');
    track.parentElement!.removeAttribute('tabindex'); // nothing to scroll by hand here
    const span = () => track.scrollWidth - innerWidth + 2 * parseFloat(getComputedStyle(track.parentElement!).paddingLeft);
    const slide = gsap.to(track, {
      x: () => -span(), ease: 'none',
      scrollTrigger: { trigger: '.places__view', start: 'center 54%', end: () => `+=${span()}`, pin: true, scrub: 0.4, invalidateOnRefresh: true, anticipatePin: 1 },
    });
    all('[data-drift]').forEach((phone) => gsap.fromTo(phone, { yPercent: 0 }, {
      yPercent: Number(phone.dataset.drift) * 34, ease: 'none',
      scrollTrigger: { trigger: '.place--iphone', containerAnimation: slide, start: 'left center', end: 'right left', scrub: true },
    }));
  });
}

export function startKeys() {
  const host = $('[data-caps]');
  const rows = all('[data-keys-row]');
  let current = '';
  const show = (row: HTMLElement) => {
    const keys = row.dataset.keysRow!;
    rows.forEach((r) => r.classList.toggle('now', r === row));
    if (keys === current) return;
    current = keys;
    host.replaceChildren(...(JSON.parse(keys) as string[]).map((key) => {
      const cap = document.createElement('span');
      cap.className = `cap cap--big${key.length > 1 ? ' cap--wide' : ''}${calm ? '' : ' down'}`;
      cap.textContent = key;
      return cap;
    }));
    [...host.children].forEach((cap, i) => setTimeout(() => cap.classList.remove('down'), 140 + i * 70));
  };
  show(rows[0]);
  rows.forEach((row) => row.addEventListener('pointerenter', () => show(row)));
  // On scroll, the row in the middle of the screen takes over.
  addEventListener('scroll', () => {
    const middle = innerHeight / 2;
    const row = rows.find((r) => { const b = r.getBoundingClientRect(); return b.top <= middle && b.bottom > middle; });
    if (row) show(row);
  }, { passive: true });
}

export function startWord() {
  const host = $('[data-word]');
  whenNear(host, async () => {
    const [{ getStage }, { createWord }] = await Promise.all([import('~/lib/three/stage'), import('~/lib/three/word')]);
    const stage = getStage();
    if (!stage) return;
    const { view, state } = createWord(host, () => stage.drift);
    stage.add(view);
    if (calm) return void (state.rise = 1);
    gsap.to(state, { rise: 1, ease: 'none', scrollTrigger: { trigger: host, start: 'top 80%', end: 'bottom 92%', scrub: 0.6 } });
  }, '80%');
}
