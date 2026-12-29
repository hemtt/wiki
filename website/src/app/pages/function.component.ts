import { Component, computed, inject } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { map, of, switchMap } from 'rxjs';
import { DataService } from '../services/data.service';
import { FunctionDetail, entryLink } from '../models';
import { WikiTextComponent } from '../components/wiki-text/wiki-text.component';
import { SyntaxComponent } from '../shared/syntax.component';
import { ExamplesComponent } from '../shared/examples.component';
import { EntryMetaComponent } from '../shared/entry-meta.component';
import { EntryLinksComponent } from '../shared/entry-links.component';
import { FactComponent } from '../shared/fact.component';
import { DataLinksComponent } from '../shared/data-links.component';
import { KindBadgeComponent } from '../shared/kind-badge.component';
import { DevBadgeComponent } from '../shared/dev-badge.component';
import { NotFoundComponent } from './not-found.component';

@Component({
    selector: 'app-function',
    standalone: true,
    imports: [DevBadgeComponent, RouterLink, WikiTextComponent, SyntaxComponent, ExamplesComponent, EntryMetaComponent, EntryLinksComponent, FactComponent, DataLinksComponent, KindBadgeComponent, NotFoundComponent],
    template: `
    @if (!entry()) {
    <app-not-found kind="function" />
    } @else if (fn(); as f) {
    <nav class="mb-4 text-sm text-zinc-500"><a routerLink="/functions" class="link">Functions</a> /
        <a routerLink="/functions" [queryParams]="{ pkg: f.package }" class="link">{{ pkg()?.name }}</a>
        @if (group()) { / <a routerLink="/functions" [queryParams]="{ pkg: f.package, group: group() }" class="link">{{ group() }}</a> }
    </nav>
    <div class="grid gap-8 lg:grid-cols-[1fr_16rem]">
        <article class="min-w-0 space-y-8">
            <header>
                <div class="flex flex-wrap items-center gap-3">
                    <h1 class="font-mono text-3xl font-bold tracking-tight break-all">{{ f.name }}</h1>
                    <app-kind-badge [entry]="entry()!" />
                    <app-dev-badge [version]="entry()!.v" />
                    @if (!f.public) { <span class="chip chip-muted" title="Not part of the mod's public API">internal</span> }
                    @if (f.scheduled) { <span class="chip chip-muted" title="Must be run with spawn">scheduled</span> }
                </div>
                <app-entry-meta [since]="f.since" [argument]="f.argument_loc" [effect]="f.effect_loc" />
            </header>

            @if (!f.public) {
            <div class="callout callout-warn">This is an internal function of {{ pkg()?.name }}: it is not part of its public API and may change without notice.</div>
            }

            <section class="prose-wiki">
                @if (f.desc) { <app-wiki-text [source]="f.desc"></app-wiki-text> } @else { <p class="text-zinc-500">No description.</p> }
            </section>

            <section>
                <h2 class="section-title">Syntax</h2>
                <div class="space-y-6">
                    @for (s of f.syntax; track $index) { <app-syntax [index]="$index + 1" [syntax]="s" [name]="f.name" [function]="true" [scheduled]="!!f.scheduled" /> }
                </div>
            </section>

            @if (f.examples?.length) {
            <section><h2 class="section-title">Examples</h2><app-examples [examples]="f.examples" [code]="f.package !== 'arma3'" /></section>
            }
            @if (f.see_also?.length) {
            <section><h2 class="section-title">See also</h2><app-entry-links [names]="f.see_also" /></section>
            }
            @if (f.referenced_by.length) {
            <section><h2 class="section-title">Mentioned by</h2><app-entry-links [names]="f.referenced_by" /></section>
            }
            @if (siblings().length) {
            <section>
                <h2 class="section-title">More in {{ group() }}</h2>
                <app-entry-links [names]="siblings()" />
            </section>
            }
        </article>

        <aside class="lg:sticky lg:top-24 lg:self-start">
            <div class="card divide-y divide-zinc-200 px-4 py-2 dark:divide-zinc-800">
                <app-fact label="Package">
                    <a [href]="pkg()?.url" target="_blank" rel="noopener" class="link">{{ pkg()?.name }}</a>
                </app-fact>
                @if (group()) {
                <app-fact [label]="f.package === 'arma3' ? 'Group' : 'Component'">
                    <a routerLink="/functions" [queryParams]="{ pkg: f.package, group: group() }" class="pill">{{ group() }}</a>
                </app-fact>
                }
                <app-fact label="API">{{ f.public ? 'Public' : 'Internal' }}</app-fact>
                @if (f.source) {
                <app-fact label="Source">
                    <a class="link break-all" [href]="f.source" target="_blank" rel="noopener">{{ f.package === 'arma3' ? 'BI Community Wiki' : sourceFile() }}</a>
                </app-fact>
                }
                <app-fact label="Data"><app-data-links [entry]="entry()!" /></app-fact>
            </div>
        </aside>
    </div>
    }`,
})
export class FunctionComponent {
    private data = inject(DataService);
    private route = inject(ActivatedRoute);

    private found = this.route.paramMap.pipe(map((p) => this.data.find('f', p.get('name') ?? '', p.get('package') ?? '')));
    readonly entry = toSignal(this.found);
    readonly fn = toSignal(this.found.pipe(switchMap((e) => (e ? this.data.detail<FunctionDetail>(e) : of(null)))));

    readonly pkg = computed(() => this.data.index()?.packages.find((p) => p.id === this.entry()?.p));
    readonly group = computed(() => this.entry()?.g?.[0] ?? null);
    readonly siblings = computed(() => {
        const entry = this.entry();
        const group = this.group();
        if (!entry || !group) return [];
        return this.data
            .entries()
            .filter((e) => e.k === 'f' && e.p === entry.p && e.g?.includes(group) && e.f !== entry.f && !e.x?.includes('i'))
            .slice(0, 40)
            .map((e) => e.n);
    });
    readonly sourceFile = computed(() => this.fn()?.source?.split('/').slice(-3).join('/') ?? '');

    link = entryLink;
}
