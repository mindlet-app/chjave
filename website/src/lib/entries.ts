// The example store, the one of the screenshots of the app. All of it is made up.
export type Entry = { name: string; folder: string; otp?: boolean };

export const entries: Entry[] = [
  { name: 'github.com', folder: 'dev', otp: true },
  { name: 'figma.com', folder: 'studio', otp: true },
  { name: 'mail', folder: 'studio' },
  { name: 'stripe-test', folder: 'dev' },
  { name: 'shop', folder: 'clients/aurore', otp: true },
  { name: 'domain', folder: 'clients/aurore' },
  { name: 'hosting', folder: 'clients/indigo' },
  { name: 'npmjs.com', folder: 'dev', otp: true },
  { name: 'postgres', folder: 'dev' },
  { name: 'video', folder: 'studio/social' },
  { name: 'registrar', folder: 'studio/vela' },
  { name: 'bank', folder: 'home', otp: true },
  { name: 'power', folder: 'home' },
  { name: 'wifi', folder: 'home' },
];

// The files of the 3D drawer, folder by folder.
const drawer: Record<string, string> = {
  'clients/aurore': 'domain shop mail analytics newsletter',
  'clients/indigo': 'hosting dns backup',
  'clients/lumen': 'cms storage maps monitoring',
  dev: 'github.com npmjs.com postgres stripe-test registry sentry ci',
  home: 'bank power wifi insurance taxes water',
  studio: 'figma.com mail fonts printer calendar',
  'studio/social': 'video photos forum',
  'studio/vela': 'registrar repository staging payments',
  travel: 'trains ferry hotel passport',
};
export const files = Object.entries(drawer).map(([folder, names]) => names.split(' ').map((n) => `${folder}/${n}.gpg`));

/** Repeatable noise: the same encrypted text at each build. */
export function noise(seed: number) {
  let s = seed;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}
const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
export function cipher(length: number, random: () => number) {
  return Array.from({ length }, () => ALPHABET[Math.floor(random() * 64)]).join('');
}
