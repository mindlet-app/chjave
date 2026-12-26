# chjave.app

The website of Chjave: the home page and the brand page, in English (`/`) and in French (`/fr`).

```bash
npm install
npm run dev
```

It opens on http://localhost:4321.

## Where to change what

| To change | File |
| --- | --- |
| A text | `src/i18n/en.ts` and `src/i18n/fr.ts` |
| The version offered for download | `src/lib/links.ts` |
| A screenshot | `../docs/images/`, shared with the README of the project |
| A colour, the logotype, the icons | `../design/brand/build_identity.py`, which rewrites what the site uses |
| The key, the corridor, the files and the logotype in 3D | `src/lib/three/` |
| The image shown when the link is shared | `npm run share-image`, with the site running |

## Publishing

`wrangler.jsonc` describes the Worker `chjave-app`, which serves `dist/` on chjave.app.

```bash
npm run build
npx wrangler deploy
```

## Rules

- No real account or password: all the example data is made up.
- No outside service: no remote font, no analytics, no cookie.
- The effects are written for Chjave. Nothing is copied from a library whose licence forbids it.
- With reduced motion, the site reads without movement.
