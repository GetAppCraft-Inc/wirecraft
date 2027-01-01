import { Component } from '@angular/core';

import { Build } from '../build/build';
import { Download } from '../download/download';
import { Features } from '../features/features';
import { Filters } from '../filters/filters';
import { Hero } from '../hero/hero';
import { Platforms } from '../platforms/platforms';
import { Questions } from '../questions/questions';
import { describePage } from '../seo';

@Component({
  selector: 'app-home',
  imports: [Hero, Filters, Features, Platforms, Download, Build, Questions],
  template: `
    <a class="skip" href="#main">Skip to content</a>
    <main id="main">
      <app-hero />
      <app-filters />
      <app-features />
      <app-platforms />
      <app-download />
      <app-build />
      <app-questions />
    </main>
  `,
})
export class Home {
  constructor() {
    describePage(
      'WireCraft: see every request your apps make',
      'WireCraft is an open-source desktop HTTPS debugging proxy with a Rust core. Capture, inspect, rewrite and replay HTTP, WebSocket and gRPC traffic on your own machine.',
      '/',
    );
  }
}
