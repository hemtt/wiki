import { Component, computed, inject } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toSignal } from '@angular/core/rxjs-interop';
import { DecimalPipe } from '@angular/common';
import { DataService } from '../services/data.service';
import { TypeCounts } from '../models';
import { TYPES, TypeInfo } from '../util/types';

const GROUPS: TypeInfo['group'][] = ['Basic', 'Arrays', 'Positions', 'Game', 'UI', 'Control flow', 'Special'];

/** Every data type, grouped, with how often it is used. */
@Component({
    selector: 'app-types',
    standalone: true,
    imports: [RouterLink, DecimalPipe],
    template: `
    <h1 class="text-3xl font-bold tracking-tight">Data types</h1>
    <p class="mt-1 text-zinc-600 dark:text-zinc-400">The types of values that commands, functions and event handlers take and return. Counts: <span class="font-mono text-sm">accepted by · returned by</span>.</p>
    @for (group of groups(); track group.name) {
    <section class="mt-8">
        <h2 class="section-title">{{ group.name }}</h2>
        <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
            @for (t of group.types; track t.id) {
            <a [routerLink]="['/types', t.id]" class="card block p-4 hover:border-lime-500">
                <div class="flex items-baseline justify-between gap-2">
                    <span class="type-link font-semibold">{{ t.info.name }}</span>
                    <span class="font-mono text-xs text-zinc-500" title="accepted by · returned by">{{ t.accepts | number }} · {{ t.returns | number }}</span>
                </div>
                <p class="mt-1 line-clamp-2 text-sm text-zinc-600 dark:text-zinc-400">{{ t.info.summary }}</p>
            </a>
            }
        </div>
    </section>
    }`,
})
export class TypesComponent {
    private data = inject(DataService);
    private counts = toSignal(this.data.types(), { initialValue: {} as TypeCounts });

    readonly groups = computed(() => {
        const counts = this.counts();
        return GROUPS.map((name) => ({
            name,
            types: Object.entries(TYPES)
                .filter(([, info]) => info.group === name)
                .map(([id, info]) => ({ id, info, accepts: counts[id]?.accepts ?? 0, returns: counts[id]?.returns ?? 0 })),
        })).filter((g) => g.types.length);
    });
}
