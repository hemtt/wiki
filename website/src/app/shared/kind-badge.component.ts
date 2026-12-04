import { Component, computed, inject, input } from '@angular/core';
import { DataService } from '../services/data.service';
import { Entry } from '../models';

/** `Command`, `ACE3`, `Mission EH`: what an entry is, color-coded. */
@Component({
    selector: 'app-kind-badge',
    standalone: true,
    template: `<span class="chip" [class]="cls()">{{ label() }}</span>`,
})
export class KindBadgeComponent {
    private data = inject(DataService);
    readonly entry = input.required<Entry>();

    readonly label = computed(() => {
        const e = this.entry();
        if (e.k === 'c') return 'Command';
        if (e.k === 'e') {
            const ns = this.data.index()?.namespaces.find((n) => n.id === e.p);
            return `${ns?.name ?? e.p} EH`;
        }
        const pkg = this.data.index()?.packages.find((p) => p.id === e.p);
        return pkg?.name ?? e.p ?? 'Function';
    });

    readonly cls = computed(() => {
        const e = this.entry();
        return e.k === 'c' ? 'chip-command' : e.k === 'e' ? 'chip-event' : e.p === 'arma3' ? 'chip-function' : 'chip-mod';
    });
}
