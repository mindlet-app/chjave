// The sharing image (public/og.png): the 3D key of the brand page, the logotype and the title.
// Run `npm run dev` first, then `npm run share-image`.
import { chromium } from 'playwright';

const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=metal'] });
const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, reducedMotion: 'reduce' });
await page.goto('http://localhost:4321/brand');
await page.waitForSelector('[data-key] canvas');
await page.evaluate(() => {
  const logo = document.querySelector('.island .logotype').cloneNode(true);
  logo.style.cssText = 'position:absolute;left:64px;top:60px;width:260px;color:var(--lait)';
  logo.querySelector('.heart').style.fill = 'var(--lavande)';
  const title = document.createElement('p');
  title.style.cssText = 'position:absolute;left:60px;bottom:52px;font:560 66px/0.98 var(--sans);letter-spacing:-0.052em';
  title.innerHTML = 'Your passwords,<br>in files you own<i class="dot" style="background:var(--lavande)"></i>';
  document.querySelector('.b-hero').append(logo, title);
  document.querySelectorAll('.bar, .b-hero__copy, .b-hero__turn').forEach((e) => (e.style.display = 'none'));
  document.querySelector('.b-hero').style.cssText = 'height:630px;min-height:0';
});
await page.waitForTimeout(800);
await page.screenshot({ path: new URL('../public/og.png', import.meta.url).pathname });
await browser.close();
