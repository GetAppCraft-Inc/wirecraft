import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';

@Component({
  selector: 'app-questions',
  imports: [RouterLink],
  templateUrl: './questions.html',
  styleUrl: './questions.css',
})
export class Questions {
  protected readonly questions = [
    {
      q: 'Does my traffic leave my computer?',
      a: 'No. There is no account and no telemetry. WireCraft contacts the servers your own apps ask for, and GitHub to look for a new version, which you can switch off.',
      link: 'What is stored, and where',
      page: '/docs/privacy',
    },
    {
      q: 'Why does it need a certificate?',
      a: 'To read HTTPS, WireCraft has to answer in the server’s name. It signs those answers with a root certificate made on your machine, which you choose to trust.',
      link: 'How the certificate works',
      page: '/docs/certificate',
    },
    {
      q: 'Can it read every app?',
      a: 'No. Apps that pin their certificate refuse the connection, and Android apps have to allow user certificates. You can pass such hosts through untouched.',
      link: 'When an app refuses',
      page: '/docs/troubleshooting',
      fragment: 'one-app-fails-and-others-work',
    },
    {
      q: 'Can I open my Charles sessions?',
      a: 'Yes, when you export them as JSON or HAR. The binary .chls format can’t be read.',
      link: 'Import and export',
      page: '/docs/replay',
      fragment: 'import-and-export',
    },
    {
      q: 'What does it cost?',
      a: 'Nothing. It is open source under the MIT licence.',
      link: 'Build it yourself',
      page: '/docs/build',
    },
    {
      q: 'Something doesn’t work. What now?',
      a: 'Look through the common problems first. If yours isn’t there, report it on GitHub.',
      link: 'Troubleshooting',
      page: '/docs/troubleshooting',
    },
  ];
}
