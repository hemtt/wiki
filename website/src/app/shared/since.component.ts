import { Component, computed, input } from '@angular/core';
import { Since } from 'src/bindings/Since';
import { GAME_SHORT } from '../models';

const ORDER = ['ofp', 'ofpe', 'arma1', 'arma2', 'arma2oa', 'tkoh', 'arma3', 'argo'];

/** "Since" chips, one per game: `Arma 3 2.18`. */
@Component({
    selector: 'app-since',
    standalone: true,
    template: `@for (s of items(); track s.game) {<span class="chip chip-since" [title]="'Added in ' + s.label">
        <img [src]="'assets/games/' + s.game + '.webp'" alt="" class="h-3.5 w-3.5 object-contain" />{{ s.label }}</span>}`,
    host: { class: 'inline-flex flex-wrap gap-1' },
})
export class SinceComponent {
    readonly since = input<Since | null | undefined>();
    readonly items = computed(() => {
        const since = this.since() as Record<string, string | null> | null | undefined;
        if (!since) return [];
        return ORDER.filter((g) => since[g]).map((g) => ({ game: g, label: `${GAME_SHORT[g]} ${since[g]}` }));
    });
}
