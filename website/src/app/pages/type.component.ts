import { Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { combineLatest, map, of, switchMap } from 'rxjs';
import { DecimalPipe } from '@angular/common';
import { DataService } from '../services/data.service';
import { Entry, TypeUsage, entryLink } from '../models';
import { TYPES } from '../util/types';
import { KindBadgeComponent } from '../shared/kind-badge.component';
import { DevBadgeComponent } from '../shared/dev-badge.component';
import { CodeBlockComponent } from '../shared/code-block.component';
import { TypeComponent } from '../components/type/type.component';
import { NotFoundComponent } from './not-found.component';

const PAGE = 100;

/** One data type: what it is, and what takes and returns it. */
@Component({
    selector: 'app-type-page',
    standalone: true,
    imports: [DevBadgeComponent, RouterLink, DecimalPipe, KindBadgeComponent, CodeBlockComponent, TypeComponent, NotFoundComponent],
    template: `
    @if (!info()) {
    <app-not-found kind="data type" />
    } @else {
    <nav class="mb-4 text-sm text-zinc-500"><a routerLink="/types" class="link">Data types</a> / {{ info()!.group }}</nav>
    <div class="grid gap-8 lg:grid-cols-[1fr_16rem]">
        <article class="min-w-0 space-y-8">
            <header>
                <h1 class="font-mono text-3xl font-bold tracking-tight">{{ info()!.name }}</h1>
                <p class="mt-3 text-lg text-zinc-700 dark:text-zinc-300">{{ info()!.summary }}</p>
                @for (p of info()!.details ?? []; track $index) { <p class="mt-2 text-zinc-600 dark:text-zinc-400">{{ p }}</p> }
            </header>

            @if (info()!.examples?.length) {
            <section><h2 class="section-title">Examples</h2><app-code-block [code]="info()!.examples!.join('\\n')" /></section>
            }

            <section>
                <div class="mb-3 flex flex-wrap gap-2">
                    <button type="button" class="tab" [class.tab-active]="side() === 'accepts'" (click)="setSide('accepts')">Accepted by <span class="tab-count">{{ total('accepts') | number }}</span></button>
                    <button type="button" class="tab" [class.tab-active]="side() === 'returns'" (click)="setSide('returns')">Returned by <span class="tab-count">{{ total('returns') | number }}</span></button>
                    <span class="mx-1 border-l border-zinc-300 dark:border-zinc-700"></span>
                    @for (k of kinds; track k.id) {
                    <button type="button" class="tab" [class.tab-active]="kind() === k.id" (click)="setKind(k.id)">{{ k.label }}</button>
                    }
                </div>
                <ul class="card divide-y divide-zinc-200 dark:divide-zinc-800">
                    @for (e of shown(); track e.f) {
                    <li>
                        <a [routerLink]="link(e)" class="flex flex-wrap items-center gap-2 px-4 py-2.5 hover:bg-zinc-50 dark:hover:bg-zinc-800/50">
                            <span class="font-mono text-sm font-semibold">{{ e.n }}</span>
                            <app-kind-badge [entry]="e" />
                            <app-dev-badge [version]="e.v" />
                            <span class="min-w-0 flex-1 truncate text-sm text-zinc-500">{{ e.s }}</span>
                        </a>
                    </li>
                    } @empty {
                    <li class="px-4 py-8 text-center text-sm text-zinc-500">Nothing here.</li>
                    }
                </ul>
                @if (shown().length < list().length) {
                <button type="button" class="btn mt-4 w-full" (click)="limit.set(limit() + 500)">Show more ({{ list().length - shown().length }} left)</button>
                }
            </section>
        </article>

        <aside class="lg:sticky lg:top-24 lg:self-start">
            <div class="card space-y-4 p-4">
                @if (info()!.related?.length) {
                <div>
                    <div class="section-label mb-2">Related</div>
                    <div class="flex flex-wrap gap-2">@for (r of info()!.related!; track r) { <app-type [type]="r" class="pill" /> }</div>
                </div>
                }
                <div>
                    <div class="section-label mb-1">Reference</div>
                    <a class="link text-sm" [href]="'https://community.bistudio.com/wiki/' + info()!.wiki" target="_blank" rel="noopener">BI Community Wiki</a>
                </div>
            </div>
        </aside>
    </div>
    }`,
})
export class TypePageComponent {
    private data = inject(DataService);
    private route = inject(ActivatedRoute);

    readonly kinds = [
        { id: 'all', label: 'All' },
        { id: 'c', label: 'Commands' },
        { id: 'f', label: 'Functions' },
        { id: 'e', label: 'Event Handlers' },
    ];
    readonly side = signal<'accepts' | 'returns'>('accepts');
    readonly kind = signal('all');
    readonly limit = signal(PAGE);

    private id = toSignal(this.route.paramMap.pipe(map((p) => p.get('id') ?? '')), { initialValue: '' });
    readonly info = computed(() => TYPES[this.id()]);
    readonly usage = toSignal(
        combineLatest([this.route.paramMap, this.data.types()]).pipe(
            switchMap(([p, counts]) => {
                const file = counts[p.get('id') ?? '']?.f;
                return file ? this.data.file<TypeUsage>(file) : of({ accepts: [], returns: [] } as TypeUsage);
            }),
        ),
    );

    /** public entries on one side, of the selected kind */
    private entriesOf(side: 'accepts' | 'returns'): Entry[] {
        const entries = this.data.entries();
        const kind = this.kind();
        return (this.usage()?.[side] ?? [])
            .map((i) => entries[i])
            .filter((e): e is Entry => !!e && (kind === 'all' || e.k === kind) && !e.x?.includes('i'));
    }
    total(side: 'accepts' | 'returns') {
        return this.entriesOf(side).length;
    }
    readonly list = computed(() => this.entriesOf(this.side()).sort((a, b) => a.n.localeCompare(b.n)));
    readonly shown = computed(() => this.list().slice(0, this.limit()));

    setSide(side: 'accepts' | 'returns') {
        this.side.set(side);
        this.limit.set(PAGE);
    }
    setKind(kind: string) {
        this.kind.set(kind);
        this.limit.set(PAGE);
    }

    link = entryLink;
}
