import { Component, computed, input } from '@angular/core';
import { Since } from 'src/bindings/Since';
import { SinceComponent } from './since.component';
import { LocalityComponent } from './locality.component';

/** The rows under a page title: versions on one, locality on another. */
@Component({
    selector: 'app-entry-meta',
    standalone: true,
    imports: [SinceComponent, LocalityComponent],
    template: `
    <dl class="mt-4 grid grid-cols-[5.5rem_1fr] items-center gap-x-3 gap-y-2 text-sm">
        @if (hasSince()) {
        <dt class="section-label">Since</dt>
        <dd><app-since [since]="since()" /></dd>
        }
        @if (hasLocality()) {
        <dt class="section-label">Locality</dt>
        <dd><app-locality [argument]="argument()" [effect]="effect()" [server]="server()" /></dd>
        }
    </dl>`,
})
export class EntryMetaComponent {
    readonly since = input<Since | null | undefined>();
    readonly argument = input<string | null | undefined>();
    readonly effect = input<string | null | undefined>();
    readonly server = input<boolean | null | undefined>();

    readonly hasSince = computed(() => Object.values(this.since() ?? {}).some((v) => !!v));
    readonly hasLocality = computed(
        () => (!!this.argument() && this.argument() !== 'Unspecified') || (!!this.effect() && this.effect() !== 'Unspecified') || !!this.server(),
    );
}
