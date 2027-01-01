import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';

@Component({
  selector: 'app-platforms',
  imports: [RouterLink],
  templateUrl: './platforms.html',
  styleUrl: './platforms.css',
})
export class Platforms {
  // src-tauri/src/system.rs and crates/wirecraft-core/src/procinfo.rs decide these
  protected readonly rows = [
    { what: 'Capture, inspect, rules and scripts', cells: ['Yes', 'Yes', 'Yes'] },
    { what: 'Trust the root certificate for you', cells: ['Yes', 'Yes', 'Yes'] },
    { what: 'Add it to Firefox for you', cells: ['By hand', 'By hand', 'Yes'] },
    { what: 'Switch the system proxy on and off', cells: ['By hand', 'By hand', 'Yes, GNOME and KDE'] },
    { what: 'Name the app behind a request', cells: ['From its user agent', 'From its user agent', 'Yes, from the process'] },
  ];
}
