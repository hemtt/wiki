import { Component, input } from '@angular/core';

/** A row of the facts sidebar. */
@Component({
    selector: 'app-fact',
    standalone: true,
    template: `<div class="py-2"><div class="section-label">{{ label() }}</div><div class="mt-1 text-sm"><ng-content /></div></div>`,
})
export class FactComponent {
    readonly label = input.required<string>();
}
