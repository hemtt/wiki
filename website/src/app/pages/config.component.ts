import { Component, computed, effect, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { toObservable, toSignal } from '@angular/core/rxjs-interop';
import { of, switchMap } from 'rxjs';
import { DataService } from '../services/data.service';
import { ConfigProperty } from 'src/bindings/ConfigProperty';
import { ConfigReference } from 'src/bindings/ConfigReference';
import { Finding, Statement, check, isPattern, parseConfig } from '../util/config';
import { AnchorComponent } from '../shared/anchor.component';

/** Something to check, per root class: right and wrong lines. */
const SAMPLES: Record<string, string> = {
    CfgVehicles: `class CfgVehicles {
    class MyCar: Car_F {
        scope = 2;
        displayName = "My car";
        armor = "strong";
        maxSpeed = 120;
        hiddenSelections = {"camo"};
        driverAction = "Driver_offroad01";
        transportSoldeir = 3;
    };
};`,
    CfgWeapons: `class CfgWeapons {
    class MyRifle: Rifle_Base_F {
        scope = 2;
        displayName = "My rifle";
        magazines[] = {"30Rnd_65x39_caseless_mag"};
        modes[] = {"Single", "FullAuto"};
        initSpeed = "fast";
        class Single: Mode_SemiAuto {
            reloadTime = 0.1;
            dispersion = {0.001};
        };
    };
};`,
    CfgAmmo: `class CfgAmmo {
    class MyBullet: BulletBase {
        hit = 10;
        caliber = 1.2;
        airFriction = -0.001;
        timeToLive = 6;
        tracerColor = "red";
    };
};`,
    CfgMagazines: `class CfgMagazines {
    class MyMag: CA_Magazine {
        scope = 2;
        ammo = "MyBullet";
        count = 30;
        initSpeed = 900;
        muzzleImpulseFactor = 1;
    };
};`,
};

/** The properties of the classes in a root config class, with a checker. */
@Component({
    selector: 'app-config',
    standalone: true,
    imports: [RouterLink, AnchorComponent],
    template: `
    <h1 class="text-3xl font-bold tracking-tight">Config reference</h1>
    <p class="mt-1 max-w-3xl text-zinc-600 dark:text-zinc-400">
        The properties the classes of a root config class can have, and the type of their value,
        such as <code class="inline-code whitespace-nowrap">scope = 2;</code> in a class of <code class="inline-code">CfgVehicles</code>.
    </p>

    @if (index(); as idx) {
    <nav class="mt-6 flex flex-wrap gap-2" aria-label="Root classes">
        @for (r of idx; track r.name) {
        <a [routerLink]="['/config', r.name]" class="tab" [class.tab-active]="root() === r.name">{{ r.name }} <span class="tab-count">{{ r.count }}</span></a>
        }
    </nav>
    }

    @if (reference(); as ref) {
    <details class="card group mt-4" [open]="checkerOpen()" (toggle)="checkerOpen.set($any($event.target).open)">
        <summary class="cursor-pointer select-none px-4 py-3 font-semibold marker:text-zinc-400">
            Check a config <span class="ml-1 text-sm font-normal text-zinc-500">paste a class and see what is undocumented or has the wrong type</span>
        </summary>
        <div class="grid gap-4 border-t border-zinc-200 p-4 dark:border-zinc-800 lg:grid-cols-2">
            <textarea [value]="source()" (input)="source.set($any($event.target).value)" spellcheck="false" rows="14"
                class="field min-h-[12rem] w-full resize-y font-mono text-xs leading-relaxed" aria-label="Config to check"></textarea>
            <div class="min-w-0 text-sm">
                @if (otherRoot(); as other) {
                <p class="callout callout-info mb-3">This is <code class="inline-code">{{ other }}</code>: <a class="link" [routerLink]="['/config', other]">check it there</a>.</p>
                }
                <ul class="space-y-1.5">
                    @for (e of parsed().errors; track $index) {
                    <li class="flex gap-2"><span class="w-10 shrink-0 text-right font-mono text-xs text-zinc-400">{{ e.line }}</span><span class="text-rose-600 dark:text-rose-400">✕</span><span>{{ e.message }}</span></li>
                    }
                    @for (f of findings(); track $index) {
                    <li class="flex gap-2">
                        <span class="w-10 shrink-0 text-right font-mono text-xs leading-5 text-zinc-400">{{ f.line }}</span>
                        <span [class]="severityClass[f.severity]">{{ severityIcon[f.severity] }}</span>
                        <span class="min-w-0 break-words">
                            @if (f.property) {
                            <a class="font-mono font-semibold hover:underline" [routerLink]="[]" [fragment]="anchor(f.property)" [queryParams]="{ q: null, class: null, ofp: f.property.game === 'OFP' ? '1' : null }" queryParamsHandling="merge">{{ f.name }}</a>
                            } @else {
                            <span class="font-mono font-semibold">{{ f.name }}</span>
                            }
                            <span class="text-zinc-600 dark:text-zinc-400"> · {{ f.message }}</span>
                        </span>
                    </li>
                    } @empty {
                    @if (!parsed().errors.length) { <li class="text-zinc-500">No properties to check.</li> }
                    }
                </ul>
                <p class="mt-3 text-xs text-zinc-500">Macros are not expanded. Properties of nested classes are checked only for their type.</p>
            </div>
        </div>
    </details>

    <div class="mt-6 grid gap-6 lg:grid-cols-[16rem_1fr]">
        <aside class="space-y-4 lg:sticky lg:top-24 lg:self-start">
            <input type="search" [value]="query()" (input)="set({ q: $any($event.target).value || null })"
                placeholder="Filter properties…" class="field w-full" aria-label="Filter properties" />
            <label class="flex items-center gap-2 text-sm text-zinc-700 dark:text-zinc-300">
                <input type="checkbox" [checked]="ofp()" (change)="set({ ofp: $any($event.target).checked ? '1' : null })" class="accent-lime-500" />
                Include OFP-only properties
            </label>
            <!-- All and one more filter nothing -->
            @if (classes().length > 2) {
            <select class="field w-full lg:hidden" [value]="klass() ?? ''" (change)="set({ class: $any($event.target).value || null })" aria-label="Class">
                @for (c of classes(); track c.name) { <option [value]="c.name">{{ c.label }} ({{ c.count }})</option> }
            </select>
            <div class="card hidden max-h-[60vh] overflow-y-auto p-2 lg:block">
                <div class="section-label px-2 py-1">Documented for</div>
                @for (c of classes(); track c.name) {
                <button type="button" class="facet" [class.facet-active]="(klass() ?? '') === c.name" (click)="set({ class: c.name || null })">
                    <span class="truncate">{{ c.label }}</span><span class="text-xs text-zinc-400">{{ c.count }}</span>
                </button>
                }
            </div>
            }
            <p class="text-xs text-zinc-500">
                From <a class="link" [href]="'https://community.bistudio.com/wiki/' + ref.page.replaceAll(' ', '_')" target="_blank" rel="noopener">{{ ref.page }}</a>.
                The page is old and only partly covers Arma 3; types marked <span class="chip chip-muted">from example</span> were read from its examples.
            </p>
        </aside>

        <section class="min-w-0">
            <p class="mb-2 text-sm text-zinc-500">{{ shown().length }} {{ shown().length === 1 ? 'property' : 'properties' }}</p>
            <ul class="card divide-y divide-zinc-200 dark:divide-zinc-800">
                @for (p of shown(); track $index) {
                <li [id]="anchor(p)" class="group scroll-mt-24 px-4 py-3">
                    <div class="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                        <span class="break-all font-mono font-semibold">{{ p.name }}{{ p.type.startsWith('Array') ? '[]' : '' }}</span>
                        <span class="type-link">{{ p.type }}</span>
                        @if (p.default) { <span class="break-all font-mono text-xs text-zinc-500">= {{ p.default }}</span> }
                        @if (p.class) { <span class="chip chip-muted">{{ p.class }}</span> }
                        @if (p.game) { <span class="chip chip-since">{{ p.game }}</span> }
                        @if (p.inferred) { <span class="chip chip-muted" title="Not documented: read from the example">from example</span> }
                        <app-anchor [id]="anchor(p)" label="property" />
                    </div>
                    @if (p.desc) { <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">{{ p.desc }}</p> }
                    @if (p.examples?.length) {
                    <div class="mt-1.5 flex flex-wrap gap-1">
                        @for (e of p.examples; track e) { <code class="inline-code text-xs">{{ e }}</code> }
                    </div>
                    }
                </li>
                } @empty {
                <li class="px-4 py-12 text-center text-zinc-500">Nothing matches.</li>
                }
            </ul>
        </section>
    </div>
    } @else if (index()?.length === 0) {
    <p class="mt-8 text-zinc-500">No config references in this build.</p>
    } @else {
    <div class="flex justify-center py-24"><div class="h-10 w-10 animate-spin rounded-full border-2 border-zinc-300 border-t-lime-500"></div></div>
    }`,
})
export class ConfigComponent {
    private data = inject(DataService);
    private route = inject(ActivatedRoute);
    private router = inject(Router);

    readonly index = toSignal(this.data.configIndex());
    private paramMap = toSignal(this.route.paramMap, { requireSync: true });
    private params = toSignal(this.route.queryParamMap, { requireSync: true });
    private fragment = toSignal(this.route.fragment);

    /** the root in the URL, in its documented case; the first one by default */
    readonly root = computed(() => {
        const idx = this.index() ?? [];
        const wanted = this.paramMap().get('root')?.toLowerCase();
        return idx.find((r) => r.name.toLowerCase() === wanted)?.name ?? idx[0]?.name ?? null;
    });
    readonly reference = toSignal(
        toObservable(this.root).pipe(switchMap((root) => (root ? this.data.configReference(root) : of(undefined)))),
    );

    readonly query = computed(() => this.params().get('q') ?? '');
    readonly klass = computed(() => this.params().get('class'));
    readonly ofp = computed(() => this.params().get('ofp') === '1');

    /** the properties, OFP-only ones left out unless asked for */
    private visible = computed(() => {
        const ref = this.reference();
        if (!ref) return [];
        return ref.properties.filter((p) => this.ofp() || p.game !== 'OFP');
    });

    readonly classes = computed(() => {
        const counts = new Map<string, number>();
        for (const p of this.visible()) counts.set(p.class ?? '-', (counts.get(p.class ?? '-') ?? 0) + 1);
        const named = [...counts.entries()].filter(([c]) => c !== '-').sort(([a], [b]) => a.localeCompare(b));
        return [
            { name: '', label: 'All', count: this.visible().length },
            ...(counts.has('-') ? [{ name: '-', label: 'The class itself', count: counts.get('-')! }] : []),
            ...named.map(([name, count]) => ({ name, label: name, count })),
        ];
    });

    readonly shown = computed(() => {
        const words = this.query().trim().toLowerCase().split(/\s+/).filter(Boolean);
        const klass = this.klass();
        const list = this.visible().filter((p) => {
            if (klass && (p.class ?? '-') !== klass) return false;
            const hay = `${p.name} ${(p.examples ?? []).join(' ')} ${p.desc ?? ''}`.toLowerCase();
            return words.every((w) => hay.includes(w));
        });
        if (!words.length) return list;
        // name matches first
        const q = words.join(' ');
        const rank = (p: ConfigProperty) => {
            const n = p.name.toLowerCase();
            return n === q ? 0 : n.startsWith(q) ? 1 : n.includes(q) || (p.examples ?? []).some((e) => e.toLowerCase().includes(q)) ? 2 : 3;
        };
        return [...list].sort((a, b) => rank(a) - rank(b));
    });

    // the checker
    readonly checkerOpen = signal(false);
    readonly source = signal('');
    readonly parsed = computed(() => parseConfig(this.source()));
    /** a `class CfgWeapons` in the text while CfgVehicles is shown */
    readonly otherRoot = computed(() => {
        const root = this.root()?.toLowerCase();
        const names = (this.index() ?? []).map((r) => r.name);
        const top = this.parsed().statements.find((s) => s.body && names.some((n) => n.toLowerCase() === s.name.toLowerCase()));
        const other = top && names.find((n) => n.toLowerCase() === top.name.toLowerCase());
        return other && other.toLowerCase() !== root ? other : null;
    });
    readonly findings = computed((): Finding[] => {
        const ref = this.reference();
        if (!ref || this.otherRoot()) return [];
        return check(ref, this.bodies(ref, this.parsed().statements));
    });

    readonly severityIcon = { ok: '✓', warn: '?', error: '✕' } as const;
    readonly severityClass = {
        ok: 'text-lime-600 dark:text-lime-400',
        warn: 'text-amber-600 dark:text-amber-400',
        error: 'text-rose-600 dark:text-rose-400',
    } as const;

    constructor() {
        // a new root: its sample, unless something else was typed
        effect(() => {
            const root = this.root();
            const current = this.source();
            if (root && (!current || Object.values(SAMPLES).includes(current))) this.source.set(SAMPLES[root] ?? '');
        });
        // the list loads after the router tried to scroll to the fragment
        effect(() => {
            const id = this.fragment();
            if (!id || !this.reference()) return;
            setTimeout(() => document.getElementById(id)?.scrollIntoView({ block: 'start' }));
        });
    }

    /**
     * The statements to check as the properties of an item: the bodies of the
     * classes in `class CfgVehicles {...}`, or the text itself as one body.
     */
    private bodies(ref: ConfigReference, statements: Statement[]): Statement[] {
        const root = statements.find((s) => s.body && s.name.toLowerCase() === ref.name.toLowerCase());
        if (!root) return statements;
        // each item as a top-level body: flatten them, keeping line numbers
        return root.body!.flatMap((item) => item.body ?? []);
    }

    anchor(p: ConfigProperty): string {
        const name = isPattern(p) ? p.name.replaceAll('...', '_') : p.name;
        return ['p', name.replace(/[^\w-]/g, '_'), p.class, p.game].filter(Boolean).join('-');
    }

    set(changes: Record<string, string | null>) {
        this.router.navigate([], { relativeTo: this.route, queryParams: changes, queryParamsHandling: 'merge', replaceUrl: true });
    }
}
