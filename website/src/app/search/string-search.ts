/**
 * Searching the stringtable keys: their ids and text in every language.
 * Kept free of Angular and the DOM so it runs the same in a web worker
 * (`string-search.worker.ts`) and, where a worker cannot start, on the page.
 */

import { StringsIndex, StringsSearch } from '../models';

export type StringsKeys = StringsIndex['keys'];

/** The page asks for a search; `seq` ties the answer to the asking. */
export interface StringQuery {
    seq: number;
    q: string;
    source: number | null;
    limit: number;
}

/** A key that matched: its index in the keys, and the language it matched in when that is not its id or English. */
export interface StringHit {
    i: number;
    match?: { language: string; text: string };
}

export interface StringResults {
    seq: number;
    /** how many keys match, of which `hits` holds the first `limit` */
    total: number;
    hits: StringHit[];
    /** whether every language was searched, or only ids and the start of English while the rest load */
    full: boolean;
}

export type FromPage = { type: 'init'; keys: StringsKeys; searchUrl: string } | ({ type: 'query' } & StringQuery);
export type FromSearch = ({ type: 'results' } & StringResults) | { type: 'error' };

/** The keys, searched by id and the start of their English text until `setFull` gives every language. */
export class StringSearch {
    /** per key: its id and the start of its English text, lowercased */
    private readonly short: string[];
    private full?: {
        columns: [string, string[]][];
        english: string[];
        /** per key: its id and full text in every language, lowercased */
        haystacks: string[];
    };
    /** the order of the last search, for "show more" */
    private last?: { q: string; source: number | null; full: boolean; order: number[] };

    constructor(private readonly keys: StringsKeys) {
        this.short = keys.map((k) => `${k[0]}\n${k[1]}`.toLowerCase());
    }

    get loaded(): boolean {
        return this.full !== undefined;
    }

    setFull(search: StringsSearch) {
        const columns = Object.entries(search);
        const haystacks = this.keys.map((k, i) => [k[0], ...columns.map(([, texts]) => texts[i] ?? '')].join('\n').toLowerCase());
        this.full = { columns, english: search['English'] ?? [], haystacks };
        this.last = undefined;
    }

    run({ seq, q, source, limit }: StringQuery): StringResults {
        const words = wordsOf(q);
        const order = this.order(words, source);
        const hits = order.slice(0, limit).map((i) => this.hit(i, words));
        return { seq, total: order.length, hits, full: this.loaded };
    }

    /** The keys that match, best first. */
    private order(words: string[], source: number | null): number[] {
        const q = words.join(' ');
        const full = this.loaded;
        if (this.last && this.last.q === q && this.last.source === source && this.last.full === full) return this.last.order;
        const haystacks = this.full?.haystacks ?? this.short;
        const scored: { i: number; score: number }[] = [];
        this.keys.forEach((k, i) => {
            if (source !== null && k[2] !== source) return;
            if (!words.length) {
                scored.push({ i, score: 0 });
                return;
            }
            const haystack = haystacks[i];
            if (!words.every((w) => haystack.includes(w))) return;
            const id = k[0].toLowerCase();
            const english = (this.full?.english[i] || k[1]).toLowerCase();
            const score = id === q ? 0 : id.includes(q) ? 1 : english.includes(q) ? 2 : haystack.includes(q) ? 3 : 4;
            scored.push({ i, score });
        });
        if (words.length) scored.sort((a, b) => a.score - b.score || this.keys[a.i][0].length - this.keys[b.i][0].length);
        const order = scored.map((s) => s.i);
        this.last = { q, source, full, order };
        return order;
    }

    private hit(i: number, words: string[]): StringHit {
        const missing = words.filter((w) => !this.short[i].includes(w));
        if (!this.full || !missing.length) return { i };
        const found = this.full.columns.find(([, texts]) => missing.some((w) => (texts[i] ?? '').toLowerCase().includes(w)));
        return found ? { i, match: { language: found[0], text: found[1][i] } } : { i };
    }
}

/**
 * Answers the page's messages: searches at once by what it has, and with the
 * first search fetches every language, then answers the latest search again.
 */
export class StringSearchHost {
    private search?: StringSearch;
    private searchUrl = '';
    private loading = false;
    private latest?: StringQuery;

    constructor(private readonly post: (message: FromSearch) => void) {}

    receive(message: FromPage) {
        if (message.type === 'init') {
            this.search = new StringSearch(message.keys);
            this.searchUrl = message.searchUrl;
            return;
        }
        if (!this.search) return;
        this.latest = message;
        if (message.q.trim() && !this.search.loaded) void this.load();
        this.post({ type: 'results', ...this.search.run(message) });
    }

    private async load() {
        if (this.loading || !this.search) return;
        this.loading = true;
        try {
            const response = await fetch(this.searchUrl);
            if (!response.ok) throw new Error(`${response.status}`);
            this.search.setFull((await response.json()) as StringsSearch);
            if (this.latest) this.post({ type: 'results', ...this.search.run(this.latest) });
        } catch {
            this.post({ type: 'error' });
        } finally {
            // after a failure, the next search tries again
            this.loading = false;
        }
    }
}

function wordsOf(q: string): string[] {
    return q.trim().toLowerCase().split(/\s+/).filter(Boolean);
}
