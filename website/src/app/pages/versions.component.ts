import { Component, inject } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { map } from 'rxjs';
import { DataService } from '../services/data.service';
import { GAME_NAME } from '../models';
import { DevBadgeComponent } from '../shared/dev-badge.component';

/** Every game and version, with how much each added. */
@Component({
    selector: 'app-versions',
    standalone: true,
    imports: [DevBadgeComponent, RouterLink],
    template: `
    <h1 class="text-3xl font-bold tracking-tight">Versions</h1>
    <p class="mt-1 text-zinc-600 dark:text-zinc-400">What each game update added: commands, functions, event handlers, and new syntaxes, parameters and values of existing ones.</p>
    @for (game of games(); track game.id) {
    <section class="mt-8">
        <h2 class="mb-3 flex items-center gap-2 text-lg font-semibold">
            <img [src]="'assets/games/' + game.id + '.webp'" alt="" class="h-5 w-5 object-contain" />{{ name(game.id) }}
        </h2>
        <div class="grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-6">
            @for (v of game.versions; track v.v) {
            <a [routerLink]="['/versions', game.id, v.v]" class="card flex items-baseline justify-between px-3 py-2 hover:border-lime-500" [class.dev-border]="data.isDev(game.id + ' ' + v.v)">
                <span class="font-mono font-semibold">{{ v.v }} <app-dev-badge [version]="game.id + ' ' + v.v" /></span>
                <span class="font-mono text-xs text-zinc-500">{{ v.n }}</span>
            </a>
            }
        </div>
    </section>
    }`,
})
export class VersionsComponent {
    readonly data = inject(DataService);
    /** Arma 3 first: most visitors are here for it */
    readonly games = toSignal(
        this.data.versions().pipe(map((games) => [...games].sort((a, b) => Number(b.id === 'arma3') - Number(a.id === 'arma3')))),
        { initialValue: [] },
    );
    name(id: string) {
        return GAME_NAME[id] ?? id;
    }
}
