// A replica of the quick search of the app: words in any order, and keys that answer.
import type { Entry } from '~/lib/entries';
import { announceEntry, courier } from './island';
import { calm, gsap, lenis } from './motion';

type Hit = Entry & { score: number; marks: { name: [number, number][]; folder: [number, number][] } };

const ROWS = 6;

export function match(entries: Entry[], query: string): Hit[] {
  const words = query.toLowerCase().split(/[\s/]+/).filter(Boolean);
  const hits: Hit[] = [];
  entries.forEach((entry, rank) => {
    const hit: Hit = { ...entry, score: -rank * 0.01, marks: { name: [], folder: [] } };
    const found = words.every((word) =>
      (['name', 'folder'] as const).some((field) => {
        const at = entry[field].toLowerCase().indexOf(word);
        if (at < 0) return false;
        hit.marks[field].push([at, at + word.length]);
        hit.score += (field === 'name' ? 10 : 4) + (at === 0 ? 5 : 0);
        return true;
      }));
    if (found) hits.push(hit);
  });
  return hits.sort((a, b) => b.score - a.score);
}

function marked(text: string, marks: [number, number][]) {
  const out: (string | Node)[] = [];
  let at = 0;
  for (const [from, to] of [...marks].sort((a, b) => a[0] - b[0])) {
    if (from < at) continue;
    const u = document.createElement('u');
    u.textContent = text.slice(from, to);
    out.push(text.slice(at, from), u);
    at = to;
  }
  return [...out, text.slice(at)];
}

export function startSearch(root: HTMLElement) {
  const entries: Entry[] = JSON.parse(root.dataset.entries!);
  const input = root.querySelector('input')!;
  const list = root.querySelector('ul')!;
  const count = root.querySelector('[data-count]')!;
  let hits: Hit[] = [];
  let chosen = 0;
  let touched = false;

  function draw() {
    hits = match(entries, input.value);
    chosen = Math.min(chosen, Math.max(Math.min(hits.length, ROWS) - 1, 0));
    count.textContent = `${hits.length} / ${entries.length}`;
    list.replaceChildren(...hits.slice(0, ROWS).map((hit, i) => {
      const row = document.createElement('li');
      row.className = 'quick__row';
      row.id = `quick-${i}`;
      row.role = 'option';
      row.ariaSelected = String(i === chosen);
      const name = document.createElement('div');
      name.append(...marked(hit.name, hit.marks.name));
      const folder = document.createElement('span');
      folder.append(...marked(hit.folder, hit.marks.folder));
      row.append(name, folder);
      if (hit.otp) row.append(Object.assign(document.createElement('em'), { textContent: '2FA' }));
      row.append(Object.assign(document.createElement('b'), { textContent: '↵', ariaHidden: 'true' }));
      row.addEventListener('pointermove', () => { if (chosen !== i) { chosen = i; select(); } });
      row.addEventListener('click', () => { touched = true; chosen = i; select(); copy(); });
      return row;
    }));
    if (!hits.length) list.append(Object.assign(document.createElement('li'), { className: 'quick__none', textContent: root.dataset.none }));
    select();
  }

  function select() {
    [...list.children].forEach((row, i) => { if (row.role === 'option') row.ariaSelected = String(i === chosen); });
    if (hits.length) input.setAttribute('aria-activedescendant', `quick-${chosen}`);
    else input.removeAttribute('aria-activedescendant');
  }

  function copy(quiet = false) {
    const hit = hits[chosen];
    if (!hit) return;
    const from = list.children[chosen].querySelector('b')!;
    const exit = Math.min(root.getBoundingClientRect().right + 14, innerWidth - 26);
    courier(from, exit, () => announceEntry(hit.name, quiet));
  }

  input.addEventListener('focus', () => (touched = true));
  input.addEventListener('input', () => { chosen = 0; draw(); });
  input.addEventListener('keydown', (e) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step) {
      e.preventDefault();
      const n = Math.min(hits.length, ROWS);
      if (n) chosen = (chosen + step + n) % n;
      select();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      copy();
    } else if (e.key === 'Escape') {
      input.value = '';
      draw();
    }
  });
  draw();

  // ⌥Space from anywhere on the page, as in the app.
  const caps = document.querySelectorAll<HTMLElement>('.caps [data-cap]');
  const press = (code: string, down: boolean) => caps.forEach((c) => { if (code.startsWith(c.dataset.cap!)) c.classList.toggle('down', down); });
  const summon = () => {
    const y = root.getBoundingClientRect().top + scrollY - Math.max((innerHeight - root.offsetHeight) / 2, 72);
    if (lenis) lenis.scrollTo(y, { duration: 1 });
    else scrollTo(0, y);
    input.focus({ preventScroll: true });
    input.select();
  };
  addEventListener('keydown', (e) => {
    press(e.code, true);
    if (e.altKey && !e.shiftKey && !e.metaKey && !e.ctrlKey && e.code === 'Space') {
      e.preventDefault();
      summon();
    }
  });
  addEventListener('keyup', (e) => press(e.code, false));
  addEventListener('blur', () => caps.forEach((c) => c.classList.remove('down')));
  document.querySelector('[data-summon]')!.addEventListener('click', summon);

  // The first time it is seen, it plays by itself. It stops as soon as the person takes over.
  if (calm) return;
  const wait = (s: number) => new Promise((r) => gsap.delayedCall(s, r));
  const show = async () => {
    for (const query of ['git', 'aur shop']) {
      for (let i = 1; i <= query.length; i++) {
        if (touched) return;
        input.value = query.slice(0, i);
        chosen = 0;
        draw();
        await wait(0.13);
      }
      await wait(0.7);
      const box = root.getBoundingClientRect();
      if (touched || box.bottom < 200 || box.top > innerHeight - 200) return;
      copy(true);
      await wait(6);
    }
  };
  const seen = new IntersectionObserver(([e]) => {
    if (!e.isIntersecting) return;
    seen.disconnect();
    gsap.delayedCall(0.5, show);
  }, { threshold: 0.75 });
  seen.observe(root);
}
