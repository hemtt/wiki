import { Component, computed, inject } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { map, of, switchMap } from 'rxjs';
import { DataService } from '../services/data.service';
import { EventDetail, entryLink } from '../models';
import { WikiTextComponent } from '../components/wiki-text/wiki-text.component';
import { ExamplesComponent } from '../shared/examples.component';
import { EntryMetaComponent } from '../shared/entry-meta.component';
import { ParamListComponent } from '../shared/param-list.component';
import { FactComponent } from '../shared/fact.component';
import { DataLinksComponent } from '../shared/data-links.component';
import { KindBadgeComponent } from '../shared/kind-badge.component';
import { DevBadgeComponent } from '../shared/dev-badge.component';
import { NotFoundComponent } from './not-found.component';

@Component({
    selector: 'app-event',
    standalone: true,
    imports: [DevBadgeComponent, RouterLink, WikiTextComponent, ExamplesComponent, EntryMetaComponent, ParamListComponent, FactComponent, DataLinksComponent, KindBadgeComponent, NotFoundComponent],
    template: `
    @if (!entry()) {
    <app-not-found kind="event handler" />
    } @else if (handler(); as h) {
    <nav class="mb-4 text-sm text-zinc-500"><a routerLink="/events" class="link">Event Handlers</a> /
        <a routerLink="/events" [queryParams]="{ ns: h.namespace }" class="link">{{ namespace()?.name }}</a>
    </nav>
    <div class="grid gap-8 lg:grid-cols-[1fr_16rem]">
        <article class="min-w-0 space-y-8">
            <header>
                <div class="flex flex-wrap items-center gap-3">
                    <h1 class="font-mono text-3xl font-bold tracking-tight break-all">{{ h.id }}</h1>
                    <app-kind-badge [entry]="entry()!" />
                    <app-dev-badge [version]="entry()!.v" />
                </div>
                <app-entry-meta [since]="h.since" [argument]="h.argument_loc" [effect]="h.effect_loc" />
            </header>

            <section class="prose-wiki">
                @if (h.desc) { <app-wiki-text [source]="h.desc"></app-wiki-text> } @else { <p class="text-zinc-500">No description.</p> }
            </section>

            <section>
                <h2 class="section-title">Parameters</h2>
                <p class="mb-2 text-sm text-zinc-500">Passed to the handler's code in <code class="inline-code">_this</code>.</p>
                <div class="card px-4"><app-param-list [params]="params()" /></div>
            </section>

            @if (h.examples?.length) {
            <section><h2 class="section-title">Example</h2><app-examples [examples]="h.examples" [code]="true" /></section>
            }

            <section>
                <h2 class="section-title">Other {{ namespace()?.name }} event handlers</h2>
                <div class="flex flex-wrap gap-2">
                    @for (e of others(); track e.f) { <a [routerLink]="link(e)" class="pill" [title]="e.s">{{ e.n }} <app-dev-badge [version]="e.v" /></a> }
                </div>
            </section>
        </article>

        <aside class="lg:sticky lg:top-24 lg:self-start">
            <div class="card divide-y divide-zinc-200 px-4 py-2 dark:divide-zinc-800">
                <app-fact label="Added with">
                    <div class="flex flex-col gap-1">
                    @for (c of h.commands; track c) { <a class="link font-mono" [routerLink]="['/commands', c]">{{ c }}</a> }
                    </div>
                </app-fact>
                <app-fact label="Parameters">{{ h.params.length }}</app-fact>
                <app-fact label="Data"><app-data-links [entry]="entry()!" /></app-fact>
            </div>
        </aside>
    </div>
    }`,
})
export class EventComponent {
    private data = inject(DataService);
    private route = inject(ActivatedRoute);

    private found = this.route.paramMap.pipe(map((p) => this.data.find('e', p.get('id') ?? '', p.get('namespace') ?? '')));
    readonly entry = toSignal(this.found);
    readonly handler = toSignal(this.found.pipe(switchMap((e) => (e ? this.data.detail<EventDetail>(e) : of(null)))));

    readonly namespace = computed(() => this.data.index()?.namespaces.find((n) => n.id === this.entry()?.p));
    readonly params = computed(() => (this.handler()?.params ?? []).map((p) => ({ ...p, depth: 0 })));
    readonly others = computed(() => {
        const entry = this.entry();
        return this.data.entries().filter((e) => e.k === 'e' && e.p === entry?.p && e.f !== entry?.f);
    });

    link = entryLink;
}
