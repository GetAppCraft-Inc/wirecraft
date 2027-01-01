import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';

@Component({
  selector: 'app-start',
  imports: [RouterLink],
  templateUrl: './start.html',
  styleUrl: './start.css',
})
export class Start {
  protected readonly steps = [
    { title: 'Start it', text: 'The proxy runs as soon as the window opens. There is nothing to configure and no account.' },
    { title: 'Trust its certificate', text: 'One button. WireCraft makes the certificate on your computer, and its key never leaves it.' },
    { title: 'Switch on the system proxy', text: 'Browsers and desktop apps show up at once. Your earlier settings come back when you quit.' },
  ];
}
