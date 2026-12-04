import { Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { DecimalPipe } from '@angular/common';
import { DataService } from '../services/data.service';

const PAGE = 100;

/** Search the game's stringtable keys by id or English text. */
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
                placeholder="Search keys and English text…" class="field w-full" aria-label="Search strings" />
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
            <p class="mb-2 text-sm text-zinc-500">{{ results().length | number }} {{ results().length === 1 ? 'key' : 'keys' }}</p>
            <ul class="card divide-y divide-zinc-200 dark:divide-zinc-800">
                @for (k of shown(); track k[0]) {
                <li>
                    <a [routerLink]="['/strings', k[0]]" class="block px-4 py-2.5 hover:bg-zinc-50 dark:hover:bg-zinc-800/50">
                        <div class="break-all font-mono text-sm font-semibold">{{ k[0] }}</div>
                        @if (k[1]) { <div class="mt-0.5 line-clamp-2 text-sm text-zinc-600 dark:text-zinc-400">{{ k[1] }}</div> }
                    </a>
                </li>
                } @empty {
                <li class="px-4 py-12 text-center text-zinc-500">Nothing matches.</li>
                }
            </ul>
            @if (shown().length < results().length) {
            <button type="button" class="btn mt-4 w-full" (click)="limit.set(limit() + 500)">Show more ({{ results().length - shown().length | number }} left)</button>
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

    readonly results = computed(() => {
        const idx = this.index();
        if (!idx) return [];
        const source = this.source();
        const words = this.query().trim().toLowerCase().split(/\s+/).filter(Boolean);
        const keys = idx.keys.filter((k) => source === null || k[2] === source);
        if (!words.length) return keys;
        const scored: { k: (typeof keys)[number]; score: number }[] = [];
        for (const k of keys) {
            const id = k[0].toLowerCase();
            const text = k[1].toLowerCase();
            if (!words.every((w) => id.includes(w) || text.includes(w))) continue;
            const q = words.join(' ');
            const score = id === q ? 0 : id.includes(q) ? 1 : text.includes(q) ? 2 : 3;
            scored.push({ k, score });
        }
        scored.sort((a, b) => a.score - b.score || a.k[0].length - b.k[0].length);
        return scored.map((s) => s.k);
    });
    readonly shown = computed(() => this.results().slice(0, this.limit()));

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
