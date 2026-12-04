import { Component, computed, inject } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { combineLatest, of, switchMap } from 'rxjs';
import { DataService } from '../services/data.service';
import { CodeBlockComponent } from '../shared/code-block.component';
import { FactComponent } from '../shared/fact.component';
import { NotFoundComponent } from './not-found.component';

/** Languages first in the table; the rest follow alphabetically. */
const FIRST = ['English', 'Original'];

/** One stringtable key: every language, where it is, how to use it. */
@Component({
    selector: 'app-string',
    standalone: true,
    imports: [RouterLink, CodeBlockComponent, FactComponent, NotFoundComponent],
    template: `
    @if (state(); as s) {
    @if (!s.key) {
    <app-not-found kind="string" />
    } @else {
    <nav class="mb-4 text-sm text-zinc-500"><a routerLink="/strings" class="link">Strings</a>
        @if (s.key.package) { / <a routerLink="/strings" [queryParams]="{ q: s.key.package }" class="link">{{ s.key.package }}</a> }
    </nav>
    <div class="grid gap-8 lg:grid-cols-[1fr_16rem]">
        <article class="min-w-0 space-y-8">
            <header>
                <h1 class="break-all font-mono text-2xl font-bold tracking-tight">{{ s.key.id }}</h1>
                @if (s.key.text['English']) { <p class="mt-3 text-lg text-zinc-700 dark:text-zinc-300">{{ s.key.text['English'] }}</p> }
            </header>
            <section>
                <h2 class="section-title">Use</h2>
                <app-code-block [code]="'localize &quot;' + s.key.id + '&quot;  // SQF\\n$' + s.key.id + '  // config: displayName = &quot;$' + s.key.id + '&quot;;'" />
            </section>
            <section>
                <h2 class="section-title">Languages</h2>
                <dl class="card divide-y divide-zinc-200 dark:divide-zinc-800">
                    @for (row of rows(); track row.language) {
                    <div class="grid gap-1 px-4 py-2.5 sm:grid-cols-[9rem_1fr] sm:gap-4">
                        <dt class="section-label pt-0.5">{{ row.language }}</dt>
                        <dd class="whitespace-pre-wrap break-words text-sm">{{ row.text }}</dd>
                    </div>
                    }
                </dl>
            </section>
        </article>
        <aside class="lg:sticky lg:top-24 lg:self-start">
            <div class="card divide-y divide-zinc-200 px-4 py-2 dark:divide-zinc-800">
                <app-fact label="Source"><span class="break-all font-mono text-xs">{{ s.key.source }}</span></app-fact>
                @if (s.key.dlc) { <app-fact label="Folder">{{ s.key.dlc }}</app-fact> }
                @if (s.key.container) { <app-fact label="Container"><span class="font-mono text-xs">{{ s.key.container }}</span></app-fact> }
                <app-fact label="Languages">{{ rows().length }}</app-fact>
            </div>
        </aside>
    </div>
    }
    } @else {
    <div class="flex justify-center py-24"><div class="h-10 w-10 animate-spin rounded-full border-2 border-zinc-300 border-t-lime-500"></div></div>
    }`,
})
export class StringComponent {
    private data = inject(DataService);
    private route = inject(ActivatedRoute);

    readonly state = toSignal(
        combineLatest([this.route.paramMap, this.data.strings()]).pipe(
            switchMap(([params, index]) => {
                const id = (params.get('id') ?? '').toLowerCase();
                const entry = index.keys.find((k) => k[0].toLowerCase() === id);
                return entry ? this.data.stringKey(entry[0], entry[3]).pipe(switchMap((key) => of({ key }))) : of({ key: undefined });
            }),
        ),
    );

    readonly rows = computed(() => {
        const text = this.state()?.key?.text ?? {};
        const languages = Object.keys(text).sort((a, b) => {
            const ia = FIRST.indexOf(a);
            const ib = FIRST.indexOf(b);
            if (ia !== -1 || ib !== -1) return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
            return a.localeCompare(b);
        });
        return languages.map((language) => ({ language, text: text[language] }));
    });
}
