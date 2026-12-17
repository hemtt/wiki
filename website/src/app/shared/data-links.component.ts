import { Component, computed, input } from '@angular/core';
import { Entry } from '../models';

const DIST = 'https://raw.githubusercontent.com/hemtt/wiki/dist/';

/** This entry as data: the YAML on the dist branch (what tools read), and the site's JSON. */
@Component({
    selector: 'app-data-links',
    standalone: true,
    template: `
    <div class="flex flex-wrap gap-2 font-mono text-xs">
        <a class="pill" [href]="yaml()" target="_blank" rel="noopener" title="The file on the dist branch, as tools such as HEMTT read it">YAML</a>
        <a class="pill" [href]="json()" target="_blank" rel="noopener" title="This page's data, with links to related entries">JSON</a>
    </div>`,
})
export class DataLinksComponent {
    readonly entry = input.required<Entry>();

    readonly yaml = computed(() => {
        const e = this.entry();
        // file names are the key with `/`, `*` and `:` escaped; `%` must be escaped again in a URL
        const file = (name: string) =>
            encodeURIComponent(name.replace(/\//g, '%2F').replace(/\*/g, '%2A').replace(/:/g, '%3A'));
        switch (e.k) {
            case 'c':
                return `${DIST}commands/${file(e.i)}.yml`;
            case 'f':
                return `${DIST}functions/${e.p}/${file(e.i)}.yml`;
            default:
                return `${DIST}events/${e.p}/${file(e.i)}.yml`;
        }
    });
    readonly json = computed(() => `assets/data/${this.entry().f}`);
}
