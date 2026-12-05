import { Component, computed, inject } from '@angular/core';
import { RouterLink } from '@angular/router';
import { DecimalPipe } from '@angular/common';
import { DataService } from '../services/data.service';
import { Entry, entryLink } from '../models';

/** Commands everyone looks up; shown as quick links. */
const POPULAR = ['setPosASL', 'addAction', 'remoteExec', 'createVehicle', 'getPosATL', 'forEach', 'params', 'addEventHandler', 'BIS_fnc_spawnGroup', 'CBA_fnc_addPerFrameHandler', 'ace_common_fnc_isPlayer', 'select'];

@Component({
    selector: 'app-home',
    standalone: true,
    imports: [RouterLink, DecimalPipe],
    template: `
    @if (data.index(); as index) {
    <section class="py-8 text-center">
        <h1 class="text-4xl font-bold tracking-tight sm:text-5xl">The Arma 3 scripting reference</h1>
        <p class="mx-auto mt-4 max-w-2xl text-lg text-zinc-600 dark:text-zinc-400">
            Every command, function and event handler, with typed syntax, parameters, return values and examples,
            parsed from the BI Community Wiki and the sources of popular mods. This is the data
            <a class="link" href="https://github.com/BrettMayson/HEMTT" target="_blank" rel="noopener">HEMTT</a> lints SQF with.
        </p>
        <p class="mt-4 text-sm text-zinc-500">Press <kbd class="kbd">/</kbd> to search · Arma 3 {{ index.game_version }}</p>
    </section>

    <section class="grid grid-cols-[repeat(auto-fit,minmax(14rem,1fr))] gap-4">
        <a routerLink="/commands" class="card group p-6 hover:border-lime-500">
            <div class="chip chip-command">Commands</div>
            <div class="mt-4 text-4xl font-bold">{{ index.counts.commands | number }}</div>
            <p class="mt-2 text-sm text-zinc-600 dark:text-zinc-400">Engine scripting commands: nular, unary and binary, with every syntax and locality.</p>
        </a>
        <a routerLink="/functions" class="card group p-6 hover:border-lime-500">
            <div class="chip chip-function">Functions</div>
            <div class="mt-4 text-4xl font-bold">{{ index.counts.functions | number }}</div>
            <p class="mt-2 text-sm text-zinc-600 dark:text-zinc-400">BIS_fnc_* from the base game, and the APIs of {{ modNames() }}.</p>
        </a>
        <a routerLink="/events" class="card group p-6 hover:border-lime-500">
            <div class="chip chip-event">Event Handlers</div>
            <div class="mt-4 text-4xl font-bold">{{ index.counts.events | number }}</div>
            <p class="mt-2 text-sm text-zinc-600 dark:text-zinc-400">Object, mission, UI, Eden and more, with the parameters each one receives.</p>
        </a>
        @if (index.counts.strings) {
        <a routerLink="/strings" class="card group p-6 hover:border-lime-500">
            <div class="chip chip-muted">Strings</div>
            <div class="mt-4 text-4xl font-bold">{{ index.counts.strings | number }}</div>
            <p class="mt-2 text-sm text-zinc-600 dark:text-zinc-400">Localized STR_ keys of the game, in every language it ships.</p>
        </a>
        }
        @if (index.counts.config) {
        <a routerLink="/config" class="card group p-6 hover:border-lime-500">
            <div class="chip chip-muted">Config</div>
            <div class="mt-4 text-4xl font-bold">{{ index.counts.config | number }}</div>
            <p class="mt-2 text-sm text-zinc-600 dark:text-zinc-400">Properties of CfgVehicles, CfgWeapons, CfgAmmo and CfgMagazines classes, with their types, and a checker.</p>
        </a>
        }
    </section>

    <section class="mt-10 grid gap-8 lg:grid-cols-2">
        <div>
            <h2 class="section-title">Function packages</h2>
            <ul class="card divide-y divide-zinc-200 dark:divide-zinc-800">
                @for (p of index.packages; track p.id) {
                <li class="flex items-center justify-between gap-4 px-4 py-3">
                    <a routerLink="/functions" [queryParams]="{ pkg: p.id }" class="font-semibold hover:text-lime-700">{{ p.name }}</a>
                    <span class="text-sm text-zinc-500">
                        {{ p.count | number }} functions@if (p.public !== undefined) {, {{ p.public | number }} public}
                        @if (p.commit) { · <a class="link font-mono" [href]="p.url + '/tree/' + p.commit" target="_blank" rel="noopener">{{ p.commit.slice(0, 7) }}</a> }
                    </span>
                </li>
                }
            </ul>
        </div>
        <div>
            <h2 class="section-title">Popular</h2>
            <div class="flex flex-wrap gap-2">
                @for (e of popular(); track e.f) { <a [routerLink]="link(e)" class="pill" [title]="e.s">{{ e.n }}</a> }
            </div>
            <h2 class="section-title mt-8">Use the data</h2>
            <p class="text-sm text-zinc-600 dark:text-zinc-400">
                Everything here is YAML on the <a class="link" href="https://github.com/hemtt/wiki/tree/dist" target="_blank" rel="noopener">dist branch</a>,
                updated every six hours, and available to Rust through the
                <a class="link" href="https://crates.io/crates/arma3-wiki" target="_blank" rel="noopener">arma3-wiki</a> crate.
            </p>
        </div>
    </section>
    }`,
})
export class HomeComponent {
    readonly data = inject(DataService);
    readonly popular = computed(() => POPULAR.map((n) => this.data.resolve(n)).filter((e): e is Entry => !!e));
    readonly modNames = computed(() => {
        const names = (this.data.index()?.packages ?? []).filter((p) => p.id !== 'arma3').map((p) => p.name);
        return names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}` : names.join('');
    });
    link = entryLink;
}
