import { Component, computed, effect, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { DecimalPipe } from '@angular/common';
import { DataService } from '../services/data.service';
import { StringSearchService } from '../services/string-search.service';

const PAGE = 100;

/** Search the game's stringtable keys by id or by their text in any language. */
@Component({
    selector: 'app-strings',
    standalone: true,
    imports: [RouterLink, DecimalPipe],
    template: `
    <h1 class="text-3xl font-bold tracking-tight">Strings</h1>
    <p class="mt-1 text-zinc-600 dark:text-zinc-400">
        The game's localized strings: <code class="inline-code">localize "STR_..."</code> in SQF, <code class="inline-code">$STR_...</code> in config.
    </p>
    @if (index(); as idx) {
    <div class="mt-6 grid gap-6 lg:grid-cols-[16rem_1fr]">
        <aside class="space-y-4">
            <input type="search" [value]="query()" (input)="set({ q: $any($event.target).value || null })"
                placeholder="Search keys and text, any language…" class="field w-full" aria-label="Search strings" />
            <div class="card hidden max-h-[60vh] overflow-y-auto p-2 lg:block">
                <div class="section-label px-2 py-1">Source</div>
                <button type="button" class="facet" [class.facet-active]="source() === null" (click)="set({ source: null })">All <span class="text-xs text-zinc-400">{{ idx.keys.length | number }}</span></button>
                @for (s of idx.sources; track s.source; let i = $index) {
                <button type="button" class="facet" [class.facet-active]="source() === i" (click)="set({ source: '' + i })" [title]="s.source">
                    <span class="truncate font-mono text-xs">{{ short(s.source) }}</span><span class="text-xs text-zinc-400">{{ s.count | number }}</span>
                </button>
                }
            </div>
        </aside>
        <section>
            @if (response(); as r) {
            <p class="mb-2 text-sm text-zinc-500">
                {{ r.total | number }} {{ r.total === 1 ? 'key' : 'keys' }}
                @if (query() && !r.full) {
                <span class="text-zinc-400">· {{ failed() ? 'only ids and English: the other languages could not be loaded' : 'English so far, loading the other languages…' }}</span>
                }
            </p>
            <ul class="card divide-y divide-zinc-200 dark:divide-zinc-800">
                @for (k of shown(); track k.id) {
                <li>
                    <a [routerLink]="['/strings', k.id]" class="block px-4 py-2.5 hover:bg-zinc-50 dark:hover:bg-zinc-800/50">
                        <div class="break-all font-mono text-sm font-semibold">{{ k.id }}</div>
                        @if (k.text) { <div class="mt-0.5 line-clamp-2 text-sm text-zinc-600 dark:text-zinc-400">{{ k.text }}</div> }
                        @if (k.match) { <div class="mt-0.5 line-clamp-2 text-sm text-zinc-600 dark:text-zinc-400"><span class="section-label mr-1.5">{{ k.match.language }}</span>{{ k.match.text }}</div> }
                    </a>
                </li>
                } @empty {
                <li class="px-4 py-12 text-center text-zinc-500">Nothing matches.</li>
                }
            </ul>
            @if (shown().length < r.total) {
            <button type="button" class="btn mt-4 w-full" (click)="limit.set(limit() + 500)">Show more ({{ r.total - shown().length | number }} left)</button>
            }
            }
        </section>
    </div>
    } @else {
    <div class="flex justify-center py-24"><div class="h-10 w-10 animate-spin rounded-full border-2 border-zinc-300 border-t-lime-500"></div></div>
    }`,
})
export class StringsComponent {
    private data = inject(DataService);
    private route = inject(ActivatedRoute);
    private router = inject(Router);

    readonly index = toSignal(this.data.strings());
    private params = toSignal(this.route.queryParamMap, { requireSync: true });
    readonly query = computed(() => this.params().get('q') ?? '');
    readonly source = computed(() => {
        const s = this.params().get('source');
        return s === null ? null : Number(s);
    });
    readonly limit = signal(PAGE);

    /** The search runs in a web worker; this is its answer to the latest query. */
    private readonly searcher = inject(StringSearchService);
    readonly response = this.searcher.results;
    readonly failed = this.searcher.failed;

    constructor() {
        effect(() => {
            const idx = this.index();
            if (idx) this.searcher.query(idx.keys, this.query(), this.source(), this.limit());
        });
    }

    /** The results to list, with the language each matched in when that is not its id or English. */
    readonly shown = computed(() => {
        const keys = this.index()?.keys;
        const response = this.response();
        if (!keys || !response) return [];
        return response.hits.map(({ i, match }) => ({ id: keys[i][0], text: keys[i][1], match }));
    });

    /** `Addons/language_f.pbo` -> `language_f`, with the DLC folder */
    short(source: string): string {
        const parts = source.replace(/\.pbo$/i, '').split('/');
        const file = parts[parts.length - 1];
        return parts[0].toLowerCase() === 'addons' || parts[0].toLowerCase() === 'dta' ? file : `${parts[0]}: ${file}`;
    }

    set(changes: Record<string, string | null>) {
        this.limit.set(PAGE);
        this.router.navigate([], { relativeTo: this.route, queryParams: changes, queryParamsHandling: 'merge', replaceUrl: true });
    }
}
