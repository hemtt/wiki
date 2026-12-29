import { Component, computed, inject } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { map, of, switchMap } from 'rxjs';
import { DataService } from '../services/data.service';
import { CommandDetail, entryLink } from '../models';
import { WikiTextComponent } from '../components/wiki-text/wiki-text.component';
import { SyntaxComponent } from '../shared/syntax.component';
import { ExamplesComponent } from '../shared/examples.component';
import { EntryMetaComponent } from '../shared/entry-meta.component';
import { EntryLinksComponent } from '../shared/entry-links.component';
import { FactComponent } from '../shared/fact.component';
import { DevBadgeComponent } from '../shared/dev-badge.component';
import { DataLinksComponent } from '../shared/data-links.component';
import { NotFoundComponent } from './not-found.component';

@Component({
    selector: 'app-command',
    standalone: true,
    imports: [DevBadgeComponent, RouterLink, WikiTextComponent, SyntaxComponent, ExamplesComponent, EntryMetaComponent, EntryLinksComponent, FactComponent, DataLinksComponent, NotFoundComponent],
    template: `
    @if (!entry()) {
    <app-not-found kind="command" />
    } @else if (command(); as c) {
    <nav class="mb-4 text-sm text-zinc-500"><a routerLink="/commands" class="link">Commands</a>
        @if (c.groups.length) { / <a routerLink="/commands" [queryParams]="{ group: c.groups[0] }" class="link">{{ c.groups[0] }}</a> }
    </nav>
    <div class="grid gap-8 lg:grid-cols-[1fr_16rem]">
        <article class="min-w-0 space-y-8">
            <header>
                <div class="flex flex-wrap items-center gap-3">
                    <h1 class="font-mono text-3xl font-bold tracking-tight break-all">{{ c.name }}</h1>
                    <span class="chip chip-command">Command</span>
                    <app-dev-badge [version]="entry()!.v" />
                </div>
                @if (c.alias?.length) {
                <p class="mt-2 text-sm text-zinc-500">Also written <app-entry-links [names]="c.alias" class="inline-block align-middle" /></p>
                }
                <app-entry-meta [since]="c.since" [argument]="c.argument_loc" [effect]="c.effect_loc" [server]="c.server_exec" />
            </header>

            <section class="prose-wiki"><app-wiki-text [source]="c.desc || 'No description.'"></app-wiki-text></section>

            @if (c.multiplayer_note) {
            <div class="callout callout-info"><div class="section-label mb-1">Multiplayer</div><app-wiki-text [source]="c.multiplayer_note"></app-wiki-text></div>
            }

            <section>
                <h2 class="section-title">Syntax</h2>
                <div class="space-y-6">
                    @for (s of c.syntax; track $index) { <app-syntax [index]="$index + 1" [syntax]="s" [name]="c.name" /> }
                </div>
            </section>

            @if (c.examples?.length) {
            <section><h2 class="section-title">Examples</h2><app-examples [examples]="c.examples" /></section>
            }

            @if (c.problem_notes?.length) {
            <section>
                <h2 class="section-title">Notes</h2>
                <div class="space-y-3">
                    @for (note of c.problem_notes; track $index) { <div class="callout callout-warn"><app-wiki-text [source]="note"></app-wiki-text></div> }
                </div>
            </section>
            }

            @for (ns of eventNamespaces(); track ns.id) {
            <section>
                <h2 class="section-title">{{ ns.name }} event handlers</h2>
                <div class="grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
                    @for (e of ns.events; track e.f) {
                    <a [routerLink]="link(e)" class="card block p-3 hover:border-lime-500" [title]="e.s">
                        <div class="font-mono text-sm font-semibold">{{ e.n }} <app-dev-badge [version]="e.v" /></div>
                        <div class="mt-0.5 line-clamp-2 text-xs text-zinc-500">{{ e.s }}</div>
                    </a>
                    }
                </div>
            </section>
            }

            @if (c.see_also?.length) {
            <section><h2 class="section-title">See also</h2><app-entry-links [names]="c.see_also" /></section>
            }
            @if (c.referenced_by.length) {
            <section><h2 class="section-title">Mentioned by</h2><app-entry-links [names]="c.referenced_by" /></section>
            }
        </article>

        <aside class="lg:sticky lg:top-24 lg:self-start">
            <div class="card divide-y divide-zinc-200 px-4 py-2 dark:divide-zinc-800">
                @if (c.groups.length) {
                <app-fact label="Groups">
                    <div class="flex flex-wrap gap-1">
                    @for (g of c.groups; track g) { <a routerLink="/commands" [queryParams]="{ group: g }" class="pill">{{ g }}</a> }
                    </div>
                </app-fact>
                }
                <app-fact label="Syntaxes">{{ c.syntax.length }}</app-fact>
                <app-fact label="Source">
                    <a class="link" [href]="'https://community.bistudio.com/wiki/' + c.key" target="_blank" rel="noopener">BI Community Wiki</a>
                </app-fact>
                <app-fact label="Data"><app-data-links [entry]="entry()!" /></app-fact>
            </div>
        </aside>
    </div>
    }`,
})
export class CommandComponent {
    private data = inject(DataService);
    private route = inject(ActivatedRoute);

    readonly entry = toSignal(this.route.paramMap.pipe(map((p) => this.data.find('c', p.get('key') ?? ''))));
    readonly command = toSignal(
        this.route.paramMap.pipe(
            map((p) => this.data.find('c', p.get('key') ?? '')),
            switchMap((e) => (e ? this.data.detail<CommandDetail>(e) : of(null))),
        ),
    );

    readonly eventNamespaces = computed(() => {
        const c = this.command();
        const index = this.data.index();
        if (!c || !index) return [];
        return c.event_namespaces.map((id) => ({
            id,
            name: index.namespaces.find((n) => n.id === id)?.name ?? id,
            events: this.data.entries().filter((e) => e.k === 'e' && e.p === id),
        }));
    });

    link = entryLink;
}
