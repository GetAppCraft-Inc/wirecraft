import { DOCUMENT, inject } from '@angular/core';
import { Meta, Title } from '@angular/platform-browser';

import { RELEASE, SITE } from './generated/release';
import { REPO } from './links';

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

/** What the app is, in the form search engines read. */
export function describeApp() {
  const doc = inject(DOCUMENT);
  const id = 'app-data';
  if (doc.getElementById(id)) return;
  const script = doc.createElement('script');
  script.id = id;
  script.type = 'application/ld+json';
  script.textContent = JSON.stringify({
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'WireCraft',
    applicationCategory: 'DeveloperApplication',
    operatingSystem: 'Windows, macOS, Linux',
    offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
    license: 'https://opensource.org/license/mit',
    url: SITE + '/',
    image: SITE + '/img/og.png',
    sameAs: REPO,
    ...(RELEASE && { softwareVersion: RELEASE.replace(/^v/, '') }),
  });
  doc.head.appendChild(script);
}
