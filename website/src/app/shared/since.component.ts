import { Component, computed, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Since } from 'src/bindings/Since';
import { GAME_NAME, GAME_SHORT } from '../models';

const ORDER = ['ofp', 'ofpe', 'arma1', 'arma2', 'arma2oa', 'tkoh', 'arma3', 'argo'];

/** "Since" chips, one per game, each linking to everything that version added. */
@Component({
    selector: 'app-since',
    standalone: true,
    imports: [RouterLink],
    template: `@for (s of items(); track s.game) {<a class="chip chip-since" [routerLink]="['/versions', s.game, s.version]" [title]="'Added in ' + s.title + ' — see everything this version added'">
        <img [src]="'assets/games/' + s.game + '.webp'" alt="" class="h-3.5 w-3.5 object-contain" />{{ s.label }}</a>}`,
    host: { class: 'inline-flex flex-wrap gap-1' },
})
export class SinceComponent {
    readonly since = input<Since | null | undefined>();
    readonly items = computed(() => {
        const since = this.since() as Record<string, string | null> | null | undefined;
        if (!since) return [];
        return ORDER.filter((g) => since[g]).map((g) => ({
            game: g,
            version: since[g]!,
            label: `${GAME_SHORT[g]} ${since[g]}`,
            title: `${GAME_NAME[g]} ${since[g]}`,
        }));
    });
}
