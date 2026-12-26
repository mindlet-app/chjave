import type { APIRoute } from 'astro';

const pages = ['', '/brand'];

export const GET: APIRoute = ({ site }) => {
  const link = (lang: string, path: string) => new URL((lang === 'fr' ? '/fr' : '') + path || '/', site).href;
  const urls = pages.flatMap((path) => ['en', 'fr'].map((lang) => `
  <url>
    <loc>${link(lang, path)}</loc>
    <xhtml:link rel="alternate" hreflang="en" href="${link('en', path)}"/>
    <xhtml:link rel="alternate" hreflang="fr" href="${link('fr', path)}"/>
  </url>`));
  const body = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">${urls.join('')}
</urlset>
`;
  return new Response(body, { headers: { 'Content-Type': 'application/xml' } });
};
