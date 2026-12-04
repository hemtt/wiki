import { Component, computed, inject } from '@angular/core';
import { toSignal } from '@angular/core/rxjs-interop';
import { DecimalPipe, KeyValuePipe } from '@angular/common';
import { RouterLink } from '@angular/router';
import { DataService } from '../services/data.service';
import { entryLink } from '../models';

/** How the last parse went: pages that failed or have unknown types. */
@Component({
    selector: 'app-status',
    standalone: true,
    imports: [DecimalPipe, KeyValuePipe, RouterLink],
    template: `
    <h1 class="text-3xl font-bold tracking-tight">Parser status</h1>
    <p class="mt-1 text-slate-600 dark:text-slate-400">
        Results of the last run of the parser. Pages that fail keep their last good version.
        To fix one, see <a class="link" href="https://github.com/hemtt/wiki/blob/main/WIKI_STYLE.md" target="_blank" rel="noopener">WIKI_STYLE.md</a>.
    </p>
    @if (status(); as s) {
    <div class="mt-6 grid gap-4 md:grid-cols-3">
        @for (row of rows(); track row.label) {
        <div class="card p-5">
            <div class="section-label">{{ row.label }}</div>
            <div class="mt-2 text-3xl font-bold">{{ row.percent | number: '1.0-1' }}%</div>
            <div class="mt-2 h-2 overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
                <div class="h-full rounded-full bg-emerald-500" [style.width.%]="row.percent"></div>
            </div>
            <p class="mt-2 text-sm text-slate-500">{{ row.passed | number }} parsed · {{ row.partial }} partial · {{ row.failed }} failed</p>
        </div>
        }
    </div>

    @for (group of problems(); track group.label) {
    @if (group.items.length) {
    <section class="mt-8">
        <h2 class="section-title">{{ group.label }}</h2>
        <ul class="card divide-y divide-slate-200 dark:divide-slate-800">
            @for (item of group.items; track item.name) {
            <li class="px-4 py-3 text-sm">
                @if (link(item.name); as to) { <a [routerLink]="to" class="link font-mono font-semibold">{{ item.name }}</a> }
                @else { <span class="font-mono font-semibold">{{ item.name }}</span> }
                @for (e of item.errors; track $index) { <p class="mt-1 font-mono text-xs text-red-700 dark:text-red-400">{{ e }}</p> }
            </li>
            }
        </ul>
    </section>
    }
    }

    @if ((s.mod_commits | keyvalue).length) {
    <section class="mt-8">
        <h2 class="section-title">Mod sources</h2>
        <ul class="text-sm">
            @for (m of s.mod_commits | keyvalue; track m.key) { <li class="py-0.5"><span class="inline-block w-12 font-semibold">{{ m.key }}</span><code class="inline-code">{{ m.value.slice(0, 12) }}</code></li> }
        </ul>
    </section>
    }
    } @else {
    <p class="mt-6 text-slate-500">Loading…</p>
    }`,
})
export class StatusComponent {
    private data = inject(DataService);
    readonly status = toSignal(this.data.status());

    /** `ace/ace_x_fnc_y` or a command key: its page, if it is in the index */
    link(id: string): string[] | null {
        const [first, rest] = id.includes('/') ? id.split(/\/(.*)/s) : [null, id];
        const entry = first
            ? this.data.find('f', rest, first) ?? this.data.find('e', rest, first)
            : this.data.find('c', id);
        return entry ? entryLink(entry) : null;
    }

    readonly rows = computed(() => {
        const s = this.status();
        if (!s) return [];
        const row = (label: string, passed: number, partial: number, failed: number) => ({
            label, passed, partial, failed,
            percent: (passed / Math.max(passed + partial + failed, 1)) * 100,
        });
        return [
            row('Commands', s.commands.passed, s.commands.partial.length, Object.keys(s.commands.failed).length),
            row('Functions', s.functions.passed, s.functions.partial.length, Object.keys(s.functions.failed).length),
            row('Event handlers', s.events.passed, 0, s.events.failed.length),
        ];
    });

    readonly problems = computed(() => {
        const s = this.status();
        if (!s) return [];
        const failed = (m: Record<string, string[]>) => Object.entries(m).map(([name, errors]) => ({ name, errors }));
        return [
            { label: 'Failed commands', items: failed(s.commands.failed) },
            { label: 'Failed functions', items: failed(s.functions.failed) },
            { label: 'Failed event handlers', items: s.events.failed.map((name) => ({ name, errors: [] as string[] })) },
            { label: 'Partially parsed', items: [...s.commands.partial, ...s.functions.partial].map((name) => ({ name, errors: [] as string[] })) },
        ];
    });
}
