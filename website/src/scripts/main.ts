import { replayIntro, startHero } from './hero';
import { announceCopy } from './island';
import { startSearch } from './search';
import { followBar, startDrawer, startKeys, startPlaces, startRises, startSeams, startSharing, startWall, startWord } from './sections';

// In the order of the page: each pinned block shifts the ones after it.
startHero().then(followBar);
startSearch(document.querySelector<HTMLElement>('[data-quick]')!);
startSeams();
startDrawer();
startWall();
startSharing();
startPlaces();
startKeys();
startWord();
startRises();

document.querySelector('[data-replay]')!.addEventListener('click', replayIntro);
document.querySelectorAll<HTMLElement>('[data-copy-text]').forEach((button) =>
  button.addEventListener('click', () => navigator.clipboard.writeText(button.dataset.copyText!).then(() => announceCopy())));
