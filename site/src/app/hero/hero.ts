import { Component, afterNextRender, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { RELEASE, RELEASE_MACOS } from '../generated/release';
import { download } from '../links';

/** The installer for the visitor's computer; nothing on a phone, or when there is none. */
function installer(agent: string) {
  if (!RELEASE || /Android|iPhone|iPad|CrOS/.test(agent) || navigator.maxTouchPoints > 1 && /Macintosh/.test(agent)) return undefined;
  if (/Windows/.test(agent)) return { system: 'Windows', url: download('windows-x64-setup.exe') };
  if (/Macintosh/.test(agent)) return RELEASE_MACOS ? { system: 'macOS', url: download('macos-universal.dmg') } : undefined;
  if (/Linux/.test(agent)) return { system: 'Linux', url: download('linux-x64.AppImage') };
  return undefined;
}

@Component({
  selector: 'app-hero',
  imports: [RouterLink],
  templateUrl: './hero.html',
  styleUrl: './hero.css',
})
export class Hero {
  protected readonly version = RELEASE.replace(/^v/, '');
  protected readonly macos = RELEASE_MACOS;
  protected readonly file = signal<ReturnType<typeof installer>>(undefined);

  constructor() {
    // the page is rendered ahead of time, for nobody in particular
    afterNextRender(() => this.file.set(installer(navigator.userAgent)));
  }
}
