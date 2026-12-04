import { Component, input } from '@angular/core';

/** Argument / effect locality chips (hidden when unspecified). */
@Component({
    selector: 'app-locality',
    standalone: true,
    template: `
    @if (argument() && argument() !== 'Unspecified') {
        <span class="chip" [class]="cls(argument()!)" title="Arguments must be {{ argument()!.toLowerCase() }}">{{ argument() }} arguments</span>
    }
    @if (effect() && effect() !== 'Unspecified') {
        <span class="chip" [class]="cls(effect()!)" title="The effect is {{ effect()!.toLowerCase() }}">{{ effect() }} effect</span>
    }
    @if (server()) { <span class="chip chip-server">Server only</span> }`,
    host: { class: 'inline-flex flex-wrap gap-1' },
})
export class LocalityComponent {
    readonly argument = input<string | null | undefined>();
    readonly effect = input<string | null | undefined>();
    readonly server = input<boolean | null | undefined>();

    cls(locality: string): string {
        return locality === 'Global' ? 'chip-global' : locality === 'Local' ? 'chip-local' : 'chip-server';
    }
}
