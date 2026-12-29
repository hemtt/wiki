import { Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { combineLatest, map, of, switchMap } from 'rxjs';
import { DataService } from '../services/data.service';
import { Entry, GAME_NAME, VersionItem, entryLink } from '../models';
import { KindBadgeComponent } from '../shared/kind-badge.component';
import { DevBadgeComponent } from '../shared/dev-badge.component';
import { NotFoundComponent } from './not-found.component';

interface Group {
    entry: Entry;
    isNew: boolean;
    changes: { what: string; detail?: string }[];
}

/** Everything one game version introduced. */
@Component({
    selector: 'app-version',
    standalone: true,
    imports: [DevBadgeComponent, RouterLink, KindBadgeComponent, NotFoundComponent],
    template: `
    @if (state(); as s) {
    @if (!s.file) {
    <app-not-found kind="version" />
    } @else {
    <nav class="mb-4 text-sm text-zinc-500"><a routerLink="/versions" class="link">Versions</a> / {{ s.gameName }}</nav>
    <div class="flex flex-wrap items-center justify-between gap-4">
        <h1 class="flex items-center gap-3 text-3xl font-bold tracking-tight">
            <img [src]="'assets/games/' + s.game + '.webp'" alt="" class="h-8 w-8 object-contain" />{{ s.gameName }} <span class="font-mono">{{ s.version }}</span>
            <app-dev-badge [version]="s.game + ' ' + s.version" />
        </h1>
        <div class="flex gap-2">
            @if (s.older) { <a class="btn font-mono" [routerLink]="['/versions', s.game, s.older]">← {{ s.older }}</a> }
            @if (s.newer) { <a class="btn font-mono" [routerLink]="['/versions', s.game, s.newer]">{{ s.newer }} →</a> }
        </div>
    </div>

    @if (data.isDev(s.game + ' ' + s.version)) {
    <div class="callout callout-dev mt-4">This version is not released yet: what it adds is only on the development branch, and may still change. The released version is {{ data.index()!.game_version }}.</div>
    }

    <div class="mt-6 flex flex-wrap gap-2">
        @for (f of filters; track f.id) {
        <button type="button" class="tab" [class.tab-active]="filter() === f.id" (click)="filter.set(f.id)">{{ f.label }} <span class="tab-count">{{ count(f.id) }}</span></button>
        }
    </div>

    @for (section of sections(); track section.label) {
    @if (section.groups.length) {
    <section class="mt-8">
        <h2 class="section-title">{{ section.label }} <span class="text-zinc-400">· {{ section.groups.length }}</span></h2>
        <ul class="card divide-y divide-zinc-200 dark:divide-zinc-800">
            @for (g of section.groups; track g.entry.f) {
            <li class="px-4 py-3">
                <div class="flex flex-wrap items-center gap-2">
                    <a [routerLink]="link(g.entry)" class="font-mono font-semibold hover:text-lime-700 dark:hover:text-lime-300">{{ g.entry.n }}</a>
                    <app-kind-badge [entry]="g.entry" />
                    <app-dev-badge [version]="g.entry.v" />
                </div>
                @if (g.isNew) {
                <p class="mt-1 line-clamp-2 text-sm text-zinc-600 dark:text-zinc-400">{{ g.entry.s }}</p>
                } @else {
                <ul class="mt-1 flex flex-wrap gap-1.5">
                    @for (c of g.changes; track $index) { <li class="chip chip-muted">{{ c.what }}@if (c.detail) {: {{ c.detail }}}</li> }
                </ul>
                }
            </li>
            }
        </ul>
    </section>
    }
    }
    }
    }`,
})
export class VersionComponent {
    readonly data = inject(DataService);
    private route = inject(ActivatedRoute);

    readonly filters = [
        { id: 'all', label: 'All' },
        { id: 'c', label: 'Commands' },
        { id: 'f', label: 'Functions' },
        { id: 'e', label: 'Event Handlers' },
    ];
    readonly filter = signal('all');

    readonly state = toSignal(
        combineLatest([this.route.paramMap, this.data.versions()]).pipe(
            switchMap(([params, games]) => {
                const game = params.get('game') ?? '';
                const version = params.get('version') ?? '';
                const versions = games.find((g) => g.id === game)?.versions ?? [];
                const at = versions.findIndex((v) => v.v === version);
                const file = versions[at]?.f;
                const base = {
                    game,
                    version,
                    gameName: GAME_NAME[game] ?? game,
                    file,
                    newer: at > 0 ? versions[at - 1].v : null,
                    older: at >= 0 && at < versions.length - 1 ? versions[at + 1].v : null,
                };
                return file ? this.data.file<VersionItem[]>(file).pipe(map((items) => ({ ...base, items }))) : of({ ...base, items: [] as VersionItem[] });
            }),
        ),
    );

    /** additions grouped by entry */
    private groups = computed(() => {
        const items = this.state()?.items ?? [];
        const entries = this.data.entries();
        const byEntry = new Map<number, Group>();
        for (const item of items) {
            const entry = entries[item.e];
            if (!entry) continue;
            const group = byEntry.get(item.e) ?? { entry, isNew: false, changes: [] };
            if (item.what === 'entry') group.isNew = true;
            else group.changes.push({ what: item.what === 'value' ? 'new value' : `new ${item.what}`, detail: item.detail });
            byEntry.set(item.e, group);
        }
        return [...byEntry.values()].sort((a, b) => a.entry.n.localeCompare(b.entry.n));
    });

    readonly sections = computed(() => {
        const f = this.filter();
        const groups = this.groups().filter((g) => f === 'all' || g.entry.k === f);
        return [
            { label: 'New', groups: groups.filter((g) => g.isNew) },
            { label: 'Changed', groups: groups.filter((g) => !g.isNew) },
        ];
    });

    count(kind: string) {
        return this.groups().filter((g) => kind === 'all' || g.entry.k === kind).length;
    }

    link = entryLink;
}
