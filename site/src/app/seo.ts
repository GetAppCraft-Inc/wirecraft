import { DOCUMENT, inject } from '@angular/core';
import { Meta, Title } from '@angular/platform-browser';

import { SITE } from './generated/release';

/** Title, description and address of a page, for search engines and link previews. Call it while a component is created. */
export function describePage(title: string, description: string, path: string) {
  const meta = inject(Meta);
  const url = SITE + path;
  inject(Title).setTitle(title);
  meta.updateTag({ name: 'description', content: description });
  meta.updateTag({ property: 'og:title', content: title });
  meta.updateTag({ property: 'og:description', content: description });
  meta.updateTag({ property: 'og:url', content: url });
  meta.updateTag({ property: 'og:image', content: `${SITE}/img/og.png` });
  inject(DOCUMENT).querySelector('link[rel=canonical]')?.setAttribute('href', url);
}
