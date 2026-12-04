import { Component, computed, input } from '@angular/core';
import { Syntax } from 'src/bindings/Syntax';
import { ReturnTypeComponent } from '../components/return-type/return-type.component';
import { ParamListComponent } from './param-list.component';
import { SinceComponent } from './since.component';
import { AnchorComponent } from './anchor.component';
import { argHtml, flatten, nameHtml } from './params';

/** One syntax: the call, its parameters and its return value. */
@Component({
    selector: 'app-syntax',
    standalone: true,
    imports: [ReturnTypeComponent, ParamListComponent, SinceComponent, AnchorComponent],
    host: { class: 'block scroll-mt-24', '[id]': "'syntax-' + index()" },
    template: `
    <div class="card overflow-hidden">
        <div class="group border-b border-zinc-200 bg-zinc-50 px-4 py-3 dark:border-zinc-800 dark:bg-zinc-950/40">
            <div class="mb-1.5 flex flex-wrap items-center justify-between gap-2">
                <span class="section-label">Syntax {{ index() }}<app-anchor [id]="'syntax-' + index()" label="syntax" /></span>
                <app-since [since]="syntax().since" />
            </div>
            <code class="signature block" [innerHTML]="signature()"></code>
        </div>
        <div class="px-4 py-2">
            <h4 class="section-label mt-2">Parameters</h4>
            <app-param-list [params]="params()" />
            <h4 class="section-label mt-4">Returns</h4>
            <div class="py-3 text-sm"><app-return-type [return]="syntax().ret"></app-return-type></div>
        </div>
    </div>`,
})
export class SyntaxComponent {
    readonly syntax = input.required<Syntax>();
    readonly name = input.required<string>();
    /** a function: `[args] call name` */
    readonly function = input(false);
    readonly scheduled = input(false);
    /** 1-based, for the anchor */
    readonly index = input(1);

    readonly params = computed(() => [...flatten(this.syntax().left), ...flatten(this.syntax().right)]);

    readonly signature = computed(() => {
        const call = this.syntax().call;
        const name = nameHtml(this.name());
        if (this.function()) {
            const verb = `<span class="sig-keyword">${this.scheduled() ? 'spawn' : 'call'}</span>`;
            if (call === 'Nular') return `${verb} ${name}`;
            if (typeof call === 'object' && 'Unary' in call) return `${argHtml(call.Unary)} ${verb} ${name}`;
        }
        if (call === 'Nular') return name;
        if (typeof call === 'object' && 'Unary' in call) return `${name} ${argHtml(call.Unary)}`;
        if (typeof call === 'object' && 'Binary' in call) return `${argHtml(call.Binary[0])} ${name} ${argHtml(call.Binary[1])}`;
        return name;
    });
}
