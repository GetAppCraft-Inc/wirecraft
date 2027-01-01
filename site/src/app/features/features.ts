import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';

@Component({
  selector: 'app-features',
  imports: [RouterLink],
  templateUrl: './features.html',
  styleUrl: './features.css',
})
export class Features {
  protected readonly more = [
    { title: 'Know who called.', text: 'Every request names the program that sent it, so you can look at one app alone.' },
    { title: 'Mock an endpoint.', text: 'Map Local answers with a body you typed or a file on your disk.' },
    { title: 'Swap the server.', text: 'Map Remote sends production calls to localhost, or anywhere else.' },
    { title: 'Rewrite on the fly.', text: 'Change headers, query parameters, URLs, bodies and status codes.' },
    { title: 'Try a slow network.', text: 'Throttle to 3G, Edge or your own latency and bandwidth.' },
    { title: 'Cut a host off.', text: 'Block refuses requests to a host, to see how your app copes without it.' },
    { title: 'Follow WebSockets.', text: 'Every message in both directions, while the connection is open.' },
    { title: 'Debug your phone.', text: 'Scan a QR code to put the certificate on Android and iOS.' },
    { title: 'Repeat and edit.', text: 'Send a request again as it was, or change it first in Compose.' },
    { title: 'Copy it as code.', text: 'cURL, PowerShell, fetch, Python, Go, reqwest or HTTPie.' },
    { title: 'Any kind of proxy.', text: 'HTTP, SOCKS4 and SOCKS5 on one port, for programs that speak only one of them.' },
    { title: 'Bring your sessions.', text: 'Import HAR files and Charles JSON sessions, and export HAR.' },
  ];
}
