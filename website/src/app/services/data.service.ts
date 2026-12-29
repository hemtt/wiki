import { Injectable, computed, signal } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { Observable, shareReplay } from 'rxjs';
import { ConfigIndexEntry, Entry, IndexData, Kind, StatusData, StringKey, StringsIndex, TypeCounts, VersionGame, isLater } from '../models';
import { ConfigReference } from 'src/bindings/ConfigReference';
import { catchError, map, of } from 'rxjs';

/** Loads `assets/data/index.json` once, and the detail files on demand. */
@Injectable({ providedIn: 'root' })
export class DataService {
    readonly index = signal<IndexData | null>(null);
    readonly error = signal<string | null>(null);
    readonly loaded = computed(() => this.index() !== null);
    readonly entries = computed(() => this.index()?.entries ?? []);

    /** lowercase name or wiki title -> entry, to resolve links */
    private readonly byName = computed(() => {
        const map = new Map<string, Entry>();
        for (const entry of this.entries()) {
            if (entry.k === 'e') continue;
            map.set(entry.n.toLowerCase(), entry);
            if (entry.k === 'c') {
                // the wiki title: a_%3D%3D_b -> "a == b"
                try {
                    map.set(decodeURIComponent(entry.i).replace(/_/g, ' ').toLowerCase(), entry);
                } catch {
                    // not URL-encoded
                }
                map.set(entry.i.toLowerCase(), entry);
            }
        }
        return map;
    });

    private readonly details = new Map<string, Observable<any>>();
    private status$?: Observable<StatusData>;

    constructor(private http: HttpClient) {
        this.http.get<IndexData>('assets/data/index.json').subscribe({
            next: (data) => this.index.set(data),
            error: () => this.error.set('The wiki data could not be loaded. Please refresh the page.'),
        });
    }

    /** The entry a wiki link or name points at (a command or function). */
    resolve(name: string): Entry | undefined {
        const clean = name.split('#')[0].split('|')[0].trim().toLowerCase();
        return this.byName().get(clean) ?? this.byName().get(clean.replace(/ /g, '_'));
    }

    /** Whether a version (`arma3 2.24`) is not released yet. */
    isDev(v?: string | null): boolean {
        const released = this.index()?.game_version;
        const [game, version] = (v ?? '').split(' ');
        return game === 'arma3' && !!version && !!released && isLater(version, released);
    }

    find(kind: Kind, id: string, scope?: string): Entry | undefined {
        return this.entries().find((e) => e.k === kind && e.i === id && (scope === undefined || e.p === scope));
    }

    /** The full data of an entry (cached). */
    detail<T>(entry: Entry): Observable<T> {
        return this.file<T>(entry.f);
    }

    /** Any data file, cached. */
    file<T>(path: string): Observable<T> {
        let cached = this.details.get(path);
        if (!cached) {
            cached = this.http.get<T>(`assets/data/${path}`).pipe(shareReplay(1));
            this.details.set(path, cached);
        }
        return cached;
    }

    versions(): Observable<VersionGame[]> {
        return this.file<VersionGame[]>('versions.json');
    }

    types(): Observable<TypeCounts> {
        return this.file<TypeCounts>('types.json');
    }

    /** The stringtable keys (large: only the Strings pages load it). */
    strings(): Observable<StringsIndex> {
        return this.file<StringsIndex>('strings/index.json');
    }

    /** One stringtable key with every language. */
    stringKey(id: string, bucket: number): Observable<StringKey | undefined> {
        return this.file<Record<string, StringKey>>(`strings/b/${bucket}.json`).pipe(map((b) => b[id.toLowerCase()]));
    }

    /** The config references: root classes and their property counts. */
    configIndex(): Observable<ConfigIndexEntry[]> {
        // missing until the dist branch has config references: none, not an error
        return this.file<ConfigIndexEntry[]>('config/index.json').pipe(catchError(() => of([])));
    }

    /** One config reference (`CfgVehicles`) with every property. */
    configReference(root: string): Observable<ConfigReference> {
        return this.file<ConfigReference>(`config/${root}.json`);
    }

    status(): Observable<StatusData> {
        this.status$ ??= this.http.get<StatusData>('assets/data/status.json').pipe(shareReplay(1));
        return this.status$;
    }

    /**
     * Entries matching a query, best first: exact name, name prefix, name
     * contains, then summary contains. Every word of the query must match.
     */
    search(query: string, entries: Entry[] = this.entries(), limit = Infinity): Entry[] {
        const q = query.trim().toLowerCase();
        if (!q) return entries.slice(0, limit);
        const words = q.split(/\s+/);
        const scored: { entry: Entry; score: number }[] = [];
        for (const entry of entries) {
            const name = entry.n.toLowerCase();
            let score: number;
            if (name === q) score = 0;
            else if (name.startsWith(q)) score = 1;
            else if (stripPrefix(name).startsWith(q)) score = 2;
            else if (name.includes(q)) score = 3;
            else if (words.every((w) => name.includes(w) || entry.s.toLowerCase().includes(w))) score = 4;
            else continue;
            scored.push({ entry, score: score * 1000 + Math.min(name.length, 999) });
        }
        scored.sort((a, b) => a.score - b.score);
        return scored.slice(0, limit).map((s) => s.entry);
    }
}

/** `ace_common_fnc_isPlayer` -> `isplayer`, `bis_fnc_settask` -> `settask` */
function stripPrefix(name: string): string {
    const at = name.indexOf('_fnc_');
    return at === -1 ? name : name.slice(at + 5);
}
