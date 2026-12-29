import { Component, inject, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { CodeBlockComponent } from 'src/app/shared/code-block.component';
import { DevBadgeComponent } from 'src/app/shared/dev-badge.component';
import { WNode } from './wiki-tree';
import { DataService } from 'src/app/services/data.service';
import { GAME_NAME, entryLink } from 'src/app/models';

/** The render tree of `wiki-tree.ts`. */
@Component({
    selector: 'app-wiki-nodes',
    standalone: true,
    imports: [RouterLink, CodeBlockComponent, DevBadgeComponent],
    template: `@for (n of nodes(); track $index) {
        @switch (n.t) {
            @case ('text') {<span class="whitespace-pre-line">{{ $any(n).v }}</span>}
            @case ('br') {<br />}
            @case ('b') {<strong class="font-semibold"><app-wiki-nodes [nodes]="$any(n).c" /></strong>}
            @case ('i') {<em><app-wiki-nodes [nodes]="$any(n).c" /></em>}
            @case ('u') {<u><app-wiki-nodes [nodes]="$any(n).c" /></u>}
            @case ('s') {<s><app-wiki-nodes [nodes]="$any(n).c" /></s>}
            @case ('sup') {<sup><app-wiki-nodes [nodes]="$any(n).c" /></sup>}
            @case ('sub') {<sub><app-wiki-nodes [nodes]="$any(n).c" /></sub>}
            @case ('code') {<code class="inline-code"><app-wiki-nodes [nodes]="$any(n).c" /></code>}
            @case ('var') {<var class="font-mono italic"><app-wiki-nodes [nodes]="$any(n).c" /></var>}
            @case ('link') {@let to = route($any(n).target);@if (to) {<a class="link font-medium" [routerLink]="to"><app-wiki-nodes [nodes]="$any(n).c" /></a>} @else if (external($any(n).target)) {<a class="link" [href]="external($any(n).target)" target="_blank" rel="noopener noreferrer"><app-wiki-nodes [nodes]="$any(n).c" /></a>} @else {<app-wiki-nodes [nodes]="$any(n).c" />}}
            @case ('url') {<a class="link" [href]="$any(n).href" target="_blank" rel="noopener"><app-wiki-nodes [nodes]="$any(n).c" /></a>}
            @case ('list') {
                @if ($any(n).ordered) {
                <ol class="my-2 ml-5 list-decimal space-y-1">@for (item of $any(n).items; track $index) {<li><app-wiki-nodes [nodes]="item" /></li>}</ol>
                } @else {
                <ul class="my-2 ml-5 list-disc space-y-1">@for (item of $any(n).items; track $index) {<li><app-wiki-nodes [nodes]="item" /></li>}</ul>
                }
            }
            @case ('indent') {<div class="ml-5"><app-wiki-nodes [nodes]="$any(n).c" /></div>}
            @case ('heading') {<div class="mt-3 font-semibold"><app-wiki-nodes [nodes]="$any(n).c" /></div>}
            @case ('callout') {<div class="callout my-3" [class.callout-warn]="$any(n).kind === 'warn'" [class.callout-info]="$any(n).kind === 'info'" [class.callout-danger]="$any(n).kind === 'danger'"><app-wiki-nodes [nodes]="$any(n).c" /></div>}
            @case ('game') {<a class="chip chip-since align-middle" [routerLink]="['/versions', $any(n).game.toLowerCase(), $any(n).version]" [title]="gameTitle($any(n).game, $any(n).version)">@if ($any(n).game) {<img [src]="'assets/games/' + $any(n).game.toLowerCase() + '.webp'" alt="" class="h-3.5 w-3.5 object-contain" />}{{ $any(n).version }}</a> <app-dev-badge [version]="$any(n).game.toLowerCase() + ' ' + $any(n).version" />}
            @case ('kbd') {@for (k of $any(n).keys; track $index) {@if ($index > 0) {+}<kbd class="kbd">{{ k }}</kbd>}}
            @case ('codeblock') {<app-code-block class="my-3 block" [code]="$any(n).v" />}
            @case ('locality') {<span class="chip chip-muted align-middle">{{ $any(n).v }}</span>}
        }
    }`,
})
export class WikiNodesComponent {
    private data = inject(DataService);
    readonly nodes = input<WNode[]>([]);

    /** `Arma 3 2.22` */
    gameTitle(game: string, version: string): string {
        return `${GAME_NAME[game.toLowerCase()] ?? game} ${version}`;
    }

    /** a command or function: its page here */
    route(target: string): string[] | null {
        if (target.startsWith('#')) return null;
        const entry = this.data.resolve(target);
        return entry ? entryLink(entry) : null;
    }

    /** anything else: the BI wiki (in-page anchors have nowhere to go) */
    external(target: string): string {
        const clean = target.replace(/^:/, '');
        return clean.startsWith('#') ? '' : 'https://community.bistudio.com/wiki/' + clean.replace(/ /g, '_');
    }
}
