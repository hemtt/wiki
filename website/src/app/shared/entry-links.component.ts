import { Component, computed, inject, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { DataService } from '../services/data.service';
import { entryLink } from '../models';

/** A list of names, linked to their page when known (otherwise to the BI wiki). */
@Component({
    selector: 'app-entry-links',
    standalone: true,
    imports: [RouterLink],
    template: `
    <div class="flex flex-wrap gap-2">
        @for (item of items(); track item.name) {
            @if (item.link) {
            <a [routerLink]="item.link" class="pill" [title]="item.summary">{{ item.name }}</a>
            } @else {
            <a [href]="'https://community.bistudio.com/wiki/' + item.name" target="_blank" rel="noopener" class="pill pill-external">{{ item.name }}</a>
            }
        }
    </div>`,
})
export class EntryLinksComponent {
    private data = inject(DataService);
    readonly names = input<string[] | undefined>([]);
    readonly items = computed(() =>
        (this.names() ?? [])
            .map((raw) => raw.replace(/^\[\[|\]\]$/g, '').split('|')[0].trim())
            .filter((name) => name.length > 0)
            .map((name) => {
                const entry = this.data.resolve(name);
                return { name: entry?.n ?? name, link: entry ? entryLink(entry) : null, summary: entry?.s ?? '' };
            }),
    );
}
