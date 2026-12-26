// @ts-check
import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://chjave.app',
  trailingSlash: 'ignore',
  build: { format: 'file', inlineStylesheets: 'auto' },
  i18n: { locales: ['en', 'fr'], defaultLocale: 'en', routing: { prefixDefaultLocale: false } },
  devToolbar: { enabled: false },
  // The screenshots of the app come from ../docs/images: one source for the README and the site.
  vite: { server: { fs: { allow: ['..'] } }, build: { chunkSizeWarningLimit: 900 } },
});
