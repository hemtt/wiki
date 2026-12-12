import { Injectable, signal } from '@angular/core';
import { FromPage, FromSearch, StringResults, StringSearchHost, StringsKeys } from '../search/string-search';

/**
 * Searches the stringtable keys in a web worker, so loading and searching
 * every language never holds up the page. Where a worker cannot start, the
 * same search runs on the page instead.
 */
@Injectable({ providedIn: 'root' })
export class StringSearchService {
    /** the answer to the latest search */
    readonly results = signal<StringResults | null>(null);
    /** fetching every language failed: searching ids and English only */
    readonly failed = signal(false);

    private send?: (message: FromPage) => void;
    private keys?: StringsKeys;
    private seq = 0;
    private latest?: FromPage & { type: 'query' };

    /** Search `keys` (the strings index's), answering in `results`. */
    query(keys: StringsKeys, q: string, source: number | null, limit: number) {
        if (this.keys !== keys) this.start(keys);
        this.latest = { type: 'query', seq: ++this.seq, q, source, limit };
        this.send!(this.latest);
    }

    private start(keys: StringsKeys) {
        this.keys = keys;
        this.send = this.worker() ?? this.onPage();
        this.send({ type: 'init', keys, searchUrl: new URL('assets/data/strings/search.json', document.baseURI).href });
    }

    private worker(): ((message: FromPage) => void) | undefined {
        if (typeof Worker === 'undefined') return undefined;
        try {
            const worker = new Worker(new URL('../search/string-search.worker', import.meta.url), { type: 'module' });
            worker.addEventListener('message', ({ data }: MessageEvent<FromSearch>) => this.receive(data));
            // the worker could not load: search on the page from here on
            worker.addEventListener('error', () => {
                worker.terminate();
                const keys = this.keys!;
                this.send = this.onPage();
                this.send({ type: 'init', keys, searchUrl: new URL('assets/data/strings/search.json', document.baseURI).href });
                if (this.latest) this.send(this.latest);
            });
            return (message) => worker.postMessage(message);
        } catch {
            return undefined;
        }
    }

    private onPage(): (message: FromPage) => void {
        const host = new StringSearchHost((message) => this.receive(message));
        return (message) => host.receive(message);
    }

    private receive(message: FromSearch) {
        if (message.type === 'error') {
            this.failed.set(true);
            return;
        }
        // an answer to an older search, overtaken by a newer one
        if (message.seq !== this.seq) return;
        this.failed.set(false);
        const { type: _, ...results } = message;
        this.results.set(results);
    }
}
