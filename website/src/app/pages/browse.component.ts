import { Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { map } from 'rxjs';
import { DataService } from '../services/data.service';
import { Entry, GAME_NAME, Kind, entryLink, sinceLabel } from '../models';
import { KindBadgeComponent } from '../shared/kind-badge.component';
import { DevBadgeComponent } from '../shared/dev-badge.component';

const PAGE = 100;

/** The list of commands, functions or event handlers, with filters kept in the URL. */
@Component({
    selector: 'app-browse',
    standalone: true,
    imports: [DevBadgeComponent, RouterLink, KindBadgeComponent],
    template: `
    <div class="mb-6">
        <h1 class="text-3xl font-bold tracking-tight">{{ title() }}</h1>
        <p class="mt-1 text-zinc-600 dark:text-zinc-400">{{ subtitle() }}</p>
    </div>

    @if (kind() === 'f') {
    <div class="mb-4 flex flex-wrap gap-2">
        @for (p of data.index()!.packages; track p.id) {
        <button type="button" class="tab" [class.tab-active]="scope() === p.id" (click)="set({ pkg: p.id === 'arma3' ? null : p.id, group: null })">{{ p.name }} <span class="tab-count">{{ p.count }}</span></button>
        }
    </div>
    }
    @if (kind() === 'e') {
    <div class="mb-4 flex flex-wrap gap-2">
        <button type="button" class="tab" [class.tab-active]="!scope()" (click)="set({ ns: null })">All <span class="tab-count">{{ data.index()!.counts.events }}</span></button>
        @for (n of data.index()!.namespaces; track n.id) {
        <button type="button" class="tab" [class.tab-active]="scope() === n.id" (click)="set({ ns: n.id })">{{ n.name }} <span class="tab-count">{{ n.count }}</span></button>
        }
    </div>
    @if (namespace(); as ns) {
    <p class="mb-4 text-sm text-zinc-600 dark:text-zinc-400">Added with
        @for (c of ns.commands; track c; let last = $last) {
            <a class="link font-mono" [routerLink]="['/commands', c]">{{ c }}</a>@if (!last) {, }
        }
    </p>
    }
    }

    <div class="grid gap-6 lg:grid-cols-[16rem_1fr]">
        <aside class="space-y-4">
            <input type="search" [value]="query()" (input)="set({ q: $any($event.target).value || null })"
                [placeholder]="'Filter ' + title().toLowerCase() + '…'" class="field w-full" aria-label="Filter" />
            @if (kind() === 'f' && scope() !== 'arma3') {
            <label class="flex items-center gap-2 text-sm text-zinc-700 dark:text-zinc-300">
                <input type="checkbox" [checked]="internal()" (change)="set({ internal: $any($event.target).checked ? '1' : null })" class="accent-lime-500" />
                Include internal mod functions
            </label>
            }
            @if (groups().length > 0) {
            <div class="card hidden max-h-[60vh] overflow-y-auto p-2 lg:block">
                <div class="section-label px-2 py-1">{{ kind() === 'f' && scope() && scope() !== 'arma3' ? 'Components' : 'Groups' }}</div>
                <button type="button" class="facet" [class.facet-active]="!group()" (click)="set({ group: null })">All</button>
                @for (g of groups(); track g.name) {
                <button type="button" class="facet" [class.facet-active]="group() === g.name" (click)="set({ group: g.name })">
                    <span class="truncate">{{ g.name }}</span><span class="text-xs text-zinc-400">{{ g.count }}</span>
                </button>
                }
            </div>
            <select class="field w-full lg:hidden" [value]="group() ?? ''" (change)="set({ group: $any($event.target).value || null })" aria-label="Group">
                <option value="">All groups</option>
                @for (g of groups(); track g.name) { <option [value]="g.name">{{ g.name }} ({{ g.count }})</option> }
            </select>
            }
        </aside>

        <section>
            <p class="mb-2 text-sm text-zinc-500">{{ results().length }} {{ results().length === 1 ? 'result' : 'results' }}</p>
            <ul class="card divide-y divide-zinc-200 dark:divide-zinc-800">
                @for (entry of shown(); track entry.f) {
                <li>
                    <a [routerLink]="link(entry)" class="block px-4 py-3 hover:bg-zinc-50 dark:hover:bg-zinc-800/50">
                        <div class="flex flex-wrap items-center gap-2">
                            <span class="font-mono font-semibold text-zinc-900 dark:text-zinc-100">{{ entry.n }}</span>
                            @if (kind() !== 'c') { <app-kind-badge [entry]="entry" /> }
                            @if (entry.x?.includes('i')) { <span class="chip chip-muted">internal</span> }
                            @if (entry.x?.includes('s')) { <span class="chip chip-muted">scheduled</span> }
                            @if (entry.v) { <span class="chip chip-since" [class.dev-border]="data.isDev(entry.v)" [title]="sinceTitle(entry.v)">{{ since(entry.v) }}</span> <app-dev-badge [version]="entry.v" /> }
                        </div>
                        @if (entry.s) { <p class="mt-1 line-clamp-2 text-sm text-zinc-600 dark:text-zinc-400">{{ entry.s }}</p> }
                    </a>
                </li>
                } @empty {
                <li class="px-4 py-12 text-center text-zinc-500">Nothing matches these filters.</li>
                }
            </ul>
            @if (shown().length < results().length) {
            <button type="button" class="btn mt-4 w-full" (click)="limit.set(limit() + 500)">Show more ({{ results().length - shown().length }} left)</button>
            }
        </section>
    </div>`,
})
export class BrowseComponent {
    readonly data = inject(DataService);
    private route = inject(ActivatedRoute);
    private router = inject(Router);

    readonly kind = toSignal(this.route.data.pipe(map((d) => d['kind'] as Kind)), { initialValue: 'c' as Kind });
    private params = toSignal(this.route.queryParamMap, { requireSync: true });
    readonly query = computed(() => this.params().get('q') ?? '');
    readonly group = computed(() => this.params().get('group'));
    /** functions always show one package, Arma 3 by default */
    readonly scope = computed(() =>
        this.kind() === 'e' ? this.params().get('ns') : this.kind() === 'f' ? (this.params().get('pkg') ?? 'arma3') : null,
    );
    readonly internal = computed(() => this.params().get('internal') === '1');
    readonly limit = signal(PAGE);

    readonly title = computed(() => ({ c: 'Commands', f: 'Functions', e: 'Event Handlers' })[this.kind()]);
    readonly subtitle = computed(() => {
        switch (this.kind()) {
            case 'c':
                return 'Every scripting command of the Arma 3 engine.';
            case 'f':
                return 'Base game functions (BIS_fnc_*) and the APIs of ACE3, CBA, ACRE2 and ZEN.';
            default:
                return 'Events that scripts can react to, by the commands that add them.';
        }
    });
    readonly namespace = computed(() => this.data.index()!.namespaces.find((n) => n.id === this.scope()));

    /** entries of this kind and scope, before the group and text filters */
    private scoped = computed(() => {
        const kind = this.kind();
        const scope = this.scope();
        const internal = this.internal();
        return this.data.entries().filter(
            (e) => e.k === kind && (!scope || e.p === scope) && (internal || !e.x?.includes('i')),
        );
    });

    readonly groups = computed(() => {
        const counts = new Map<string, number>();
        for (const e of this.scoped()) for (const g of e.g ?? []) counts.set(g, (counts.get(g) ?? 0) + 1);
        return [...counts.entries()].map(([name, count]) => ({ name, count })).sort((a, b) => a.name.localeCompare(b.name));
    });

    readonly results = computed(() => {
        const group = this.group();
        const entries = group ? this.scoped().filter((e) => e.g?.includes(group)) : this.scoped();
        const query = this.query();
        return query ? this.data.search(query, entries) : [...entries].sort((a, b) => a.n.localeCompare(b.n, 'en', { sensitivity: 'base' }));
    });
    readonly shown = computed(() => this.results().slice(0, this.limit()));

    link = entryLink;
    since = sinceLabel;
    /** `arma3 2.22` -> `Arma 3 2.22` */
    sinceTitle(v: string): string {
        const [game, version] = v.split(' ');
        return `${GAME_NAME[game] ?? game} ${version}`;
    }

    set(changes: Record<string, string | null>) {
        this.limit.set(PAGE);
        this.router.navigate([], { relativeTo: this.route, queryParams: changes, queryParamsHandling: 'merge', replaceUrl: true });
    }
}
