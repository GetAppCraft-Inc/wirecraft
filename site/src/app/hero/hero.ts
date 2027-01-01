import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';
import { RELEASE, RELEASE_MACOS } from '../generated/release';

@Component({
  selector: 'app-hero',
  imports: [RouterLink],
  templateUrl: './hero.html',
  styleUrl: './hero.css',
})
export class Hero {
  protected readonly version = RELEASE.replace(/^v/, '');
  protected readonly macos = RELEASE_MACOS;
}
