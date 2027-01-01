import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';
import { REPO } from '../links';

@Component({
  selector: 'app-footer',
  imports: [RouterLink],
  templateUrl: './footer.html',
  styleUrl: './footer.css',
})
export class Footer {
  protected readonly links = [
    { label: 'Source', url: REPO },
    { label: 'Releases', url: REPO + '/releases' },
    { label: 'What’s left to do', url: `${REPO}/blob/main/TASKS.md` },
    { label: 'Report a problem', url: `${REPO}/issues` },
  ];
}
