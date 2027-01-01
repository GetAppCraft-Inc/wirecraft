import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';

@Component({
  selector: 'app-filters',
  imports: [RouterLink],
  templateUrl: './filters.html',
  styleUrl: './filters.css',
})
export class Filters {
  // the keys are those of crates/wirecraft-gpui/src/query.rs
  protected readonly filters = [
    { terms: [{ key: 'status:', value: '5xx' }], does: 'Requests that failed on the server' },
    { terms: [{ key: 'host:', value: '*.example.com' }, { key: '-type:', value: 'img' }], does: 'One domain and its subdomains, without images' },
    { terms: [{ key: 'dur:', value: '>500ms' }], does: 'Requests that took longer than half a second' },
    { terms: [{ key: 'body:', value: '"card declined"' }], does: 'Text inside request and response bodies' },
    { terms: [{ key: 'method:', value: 'POST,PUT' }, { key: 'client:', value: 'curl' }], does: 'What curl sent to change something' },
    { terms: [{ key: 'size:', value: '>1mb' }], does: 'Responses larger than a megabyte' },
  ];
}
