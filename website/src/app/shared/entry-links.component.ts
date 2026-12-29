import { Component, computed, inject, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { DataService } from '../services/data.service';
import { entryLink } from '../models';
import { DevBadgeComponent } from './dev-badge.component';

/** A list of names, linked to their page when known (otherwise to the BI wiki). */
@Component({
    selector: 'app-entry-links',
    standalone: true,
    imports: [DevBadgeComponent, RouterLink],
    template: `
    <div class="flex flex-wrap gap-2">
        @for (item of items(); track item.name) {
            @if (item.link) {
            <a [routerLink]="item.link" class="pill" [title]="item.summary">{{ item.name }} <app-dev-badge [version]="item.version" /></a>
            } @else {
            <a [href]="item.href" target="_blank" rel="noopener" class="pill pill-external" [title]="item.href">{{ item.label }}</a>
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
                if (/^https?:\/\//.test(name)) {
                    return { name, link: null, version: undefined, summary: '', href: name, label: shortUrl(name) };
                }
                const entry = this.data.resolve(name);
                const [page, section] = name.split('#');
                return {
                    name: entry?.n ?? name,
                    link: entry ? entryLink(entry) : null,
                    version: entry?.v,
                    summary: entry?.s ?? '',
                    href: 'https://community.bistudio.com/wiki/' + name.replace(/ /g, '_'),
                    label: section ? `${page} › ${section}` : page,
                };
            }),
    );
}

/** `http://www.cplusplus.com/reference/cstdlib/atof/` -> `cplusplus.com/…/atof` */
function shortUrl(url: string): string {
    try {
        const u = new URL(url);
        const parts = u.pathname.split('/').filter(Boolean);
        const host = u.hostname.replace(/^www\./, '');
        return parts.length > 1 ? `${host}/…/${parts[parts.length - 1]}` : `${host}${u.pathname}`;
    } catch {
        return url;
    }
}
