import { Component, input } from '@angular/core';
import { ValueComponent } from '../components/value/value.component';
import { WikiTextComponent } from '../components/wiki-text/wiki-text.component';
import { SinceComponent } from './since.component';
import { FlatParam } from './params';

/** A list of parameters: name, type, optional/default, description. */
@Component({
    selector: 'app-param-list',
    standalone: true,
    imports: [ValueComponent, WikiTextComponent, SinceComponent],
    template: `
    <dl class="divide-y divide-slate-200 dark:divide-slate-800">
        @for (p of params(); track $index) {
        <div class="py-3 grid gap-1 sm:grid-cols-[12rem_1fr] sm:gap-4">
            <dt class="font-mono text-sm">
                <span class="font-semibold text-slate-900 dark:text-slate-100">{{ p.name }}</span>
                <div class="flex flex-wrap gap-1 mt-1">
                    @if (p.optional) { <span class="chip chip-muted">optional</span> }
                    @if (p.repeated) { <span class="chip chip-muted">repeatable</span> }
                    @if (p.since) { <app-since [since]="p.since" /> }
                </div>
            </dt>
            <dd class="text-sm min-w-0">
                <div><app-value [value]="p.type"></app-value>
                @if (p.default) { <span class="ml-2 text-slate-500">default <code class="inline-code">{{ p.default }}</code></span> }
                </div>
                @if (p.desc) {
                <div class="mt-1 text-slate-600 dark:text-slate-400"><app-wiki-text [source]="p.desc"></app-wiki-text></div>
                }
            </dd>
        </div>
        } @empty {
        <p class="py-3 text-sm text-slate-500">No parameters.</p>
        }
    </dl>`,
})
export class ParamListComponent {
    readonly params = input.required<FlatParam[]>();
}
