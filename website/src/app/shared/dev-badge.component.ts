import { Component, computed, inject, input } from '@angular/core';
import { DataService } from '../services/data.service';

/** An orange `dev` chip when a version (`arma3 2.24`) is not released yet; nothing otherwise. */
@Component({
    selector: 'app-dev-badge',
    standalone: true,
    template: `@if (dev()) {<span class="chip chip-dev" title="Not released yet: only on the development branch of Arma 3">dev</span>}`,
    // hidden without a badge, so that it takes no gap in a flex row
    host: { '[class.hidden]': '!dev()' },
})
export class DevBadgeComponent {
    private data = inject(DataService);
    /** game and version, as in `Entry.v` */
    readonly version = input<string | null | undefined>();
    readonly dev = computed(() => this.data.isDev(this.version()));
}
