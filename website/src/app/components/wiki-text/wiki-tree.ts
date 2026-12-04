/**
 * Wikitext -> a small render tree. wikiparser-node gives a flat stream
 * (quotes and HTML tags open and close as separate nodes, list items as a
 * marker followed by a range); this nests it.
 */

export type WNode =
    | { t: 'text'; v: string }
    | { t: 'b' | 'i' | 'code' | 'var' | 'sup' | 'sub' | 'u' | 's'; c: WNode[] }
    | { t: 'link'; target: string; c: WNode[] }
    | { t: 'url'; href: string; c: WNode[] }
    | { t: 'br' }
    | { t: 'list'; ordered: boolean; items: WNode[][] }
    | { t: 'indent'; c: WNode[] }
    | { t: 'callout'; kind: 'warn' | 'info' | 'danger'; c: WNode[] }
    | { t: 'game'; game: string; version?: string }
    | { t: 'kbd'; keys: string[] }
    | { t: 'locality'; v: string }
    | { t: 'heading'; c: WNode[] }
    | { t: 'codeblock'; v: string };

const INLINE_TAGS = new Set(['b', 'strong', 'i', 'em', 'code', 'tt', 'var', 'sup', 'sub', 'u', 's', 'del']);
const TAG_KIND: Record<string, string> = { strong: 'b', em: 'i', tt: 'code', del: 's' };
const GAMES: Record<string, string> = {
    ofp: 'Operation Flashpoint',
    ofpe: 'Operation Flashpoint: Elite',
    arma: 'ArmA: Armed Assault',
    arma1: 'ArmA: Armed Assault',
    arma2: 'Arma 2',
    arma2oa: 'Arma 2: Operation Arrowhead',
    oa: 'Arma 2: Operation Arrowhead',
    tkoh: 'Take On Helicopters',
    arma3: 'Arma 3',
    argo: 'Argo',
    tkom: 'Take On Mars',
    vbs: 'VBS',
};

/** An open inline element while walking the flat stream. */
interface Frame {
    t: string;
    c: WNode[];
}

interface ListLine {
    depth: number;
    ordered: boolean;
    c: WNode[];
}

export function toTree(nodes: any[]): WNode[] {
    const root: Frame = { t: 'root', c: [] };
    const stack: Frame[] = [root];
    const top = () => stack[stack.length - 1];
    const close = (t: string): boolean => {
        const at = stack.map((f) => f.t).lastIndexOf(t);
        if (at <= 0) return false;
        while (stack.length > at) {
            const frame = stack.pop()!;
            top().c.push({ t: frame.t as 'b', c: frame.c });
        }
        return true;
    };
    const toggle = (kind: string) => {
        if (!close(kind)) stack.push({ t: kind, c: [] });
    };
    let list: ListLine[] = [];
    const flushList = () => {
        if (list.length) top().c.push(buildList(list, list[0].depth));
        list = [];
    };

    for (let i = 0; i < nodes.length; i++) {
        const n = nodes[i];
        switch (n.type) {
            case 'text': {
                const text: string = n.data ?? '';
                if (list.length) {
                    // a newline ends a list item; the list goes on if the next line is one
                    if (text.trim() === '' && nodes[i + 1]?.type === 'list') break;
                    if (text.includes('\n')) {
                        flushList();
                        const rest = text.replace(/^\n/, '');
                        if (rest) top().c.push({ t: 'text', v: rest });
                        break;
                    }
                }
                top().c.push({ t: 'text', v: text });
                break;
            }
            case 'quote': {
                const q: string = n.childNodes?.[0]?.data ?? '';
                if (q.length >= 5) {
                    toggle('b');
                    toggle('i');
                } else {
                    toggle(q.length === 3 ? 'b' : 'i');
                }
                break;
            }
            case 'html': {
                const name = String(n.name).toLowerCase();
                if (name === 'br') {
                    top().c.push({ t: 'br' });
                    break;
                }
                if (!INLINE_TAGS.has(name)) break;
                const kind = TAG_KIND[name] ?? name;
                if (n.closing) close(kind);
                else stack.push({ t: kind, c: [] });
                break;
            }
            case 'list': {
                const marker: string = n.childNodes?.[0]?.data ?? '*';
                const range = nodes[i + 1]?.type === 'list-range' ? nodes[++i] : null;
                const content = range ? toTree(range.childNodes ?? []) : [];
                if (marker.startsWith(':') || marker.startsWith(';')) {
                    flushList();
                    top().c.push({ t: 'indent', c: content });
                } else {
                    list.push({ depth: marker.length, ordered: marker.endsWith('#'), c: content });
                }
                break;
            }
            case 'link':
                top().c.push(link(n));
                break;
            case 'ext-link':
            case 'free-ext-link': {
                const href = flatText(n.childNodes?.[0] ?? n).trim();
                const text: WNode[] = n.childNodes?.[1] ? toTree(n.childNodes[1].childNodes ?? []) : [{ t: 'text', v: href }];
                top().c.push({ t: 'url', href, c: text });
                break;
            }
            case 'template':
                top().c.push(...template(n));
                break;
            case 'ext': {
                const inner = n.childNodes?.find((c: any) => c.type === 'ext-inner');
                if (n.name === 'nowiki') top().c.push({ t: 'text', v: flatText(inner) });
                else if (n.name === 'syntaxhighlight' || n.name === 'sqf') top().c.push({ t: 'codeblock', v: flatText(inner).replace(/^\n+|\s+$/g, '') });
                else if (inner) top().c.push(...toTree(inner.childNodes ?? []));
                break;
            }
            case 'heading':
                top().c.push({ t: 'heading', c: toTree(n.childNodes?.[0]?.childNodes ?? []) });
                break;
            case 'magic-word':
            case 'comment':
            case 'html-attrs':
            case 'category':
            case 'file':
                break;
            default:
                if (n.childNodes?.length) top().c.push(...toTree(n.childNodes));
        }
    }
    flushList();
    while (stack.length > 1) {
        const frame = stack.pop()!;
        top().c.push({ t: frame.t as 'b', c: frame.c });
    }
    return root.c;
}

/** Nest list lines: deeper lines go under the item before them. */
function buildList(lines: ListLine[], depth: number): WNode {
    const items: WNode[][] = [];
    let i = 0;
    while (i < lines.length) {
        if (lines[i].depth <= depth || items.length === 0) {
            items.push([...lines[i].c]);
            i++;
            continue;
        }
        const nested: ListLine[] = [];
        while (i < lines.length && lines[i].depth > depth) nested.push(lines[i++]);
        items[items.length - 1].push(buildList(nested, depth + 1));
    }
    return { t: 'list', ordered: lines[0]?.ordered ?? false, items };
}

function flatText(node: any): string {
    if (!node) return '';
    if (node.type === 'text') return node.data ?? '';
    return (node.childNodes ?? []).map(flatText).join('');
}

function link(n: any): WNode {
    const target = flatText(n.childNodes?.find((c: any) => c.type === 'link-target')).trim();
    const text = n.childNodes?.find((c: any) => c.type === 'link-text');
    return { t: 'link', target, c: text ? toTree(text.childNodes ?? []) : [{ t: 'text', v: target.replace(/^:/, '') }] };
}

/** The positional parameters of a template, as node lists. */
function positional(n: any): any[][] {
    const pos: any[][] = [];
    for (const p of n.childNodes ?? []) {
        if (p.type !== 'parameter' || !/^\d+$/.test(p.name)) continue;
        pos[Number(p.name) - 1] = p.childNodes?.find((c: any) => c.type === 'parameter-value')?.childNodes ?? [];
    }
    return pos;
}

function template(n: any): WNode[] {
    const name = String(n.name ?? '').replace(/^Template:/, '').toLowerCase();
    const pos = positional(n);
    const text = (i: number) => flatText({ childNodes: pos[i] ?? [] }).trim();
    const tree = (i: number) => toTree(pos[i] ?? []);
    if (name in GAMES && pos.length === 0) return [{ t: 'text', v: GAMES[name] }];
    switch (name) {
        case 'hl':
        case 'ic':
        case 'codeinline':
        case 'mono':
            return [{ t: 'code', c: tree(0) }];
        case 'link': {
            const target = text(0);
            const label: WNode[] = pos[1] ? tree(1) : [{ t: 'text', v: target.replace(/^#/, '') }];
            if (/^https?:/.test(target)) return [{ t: 'url', href: target, c: label }];
            return [{ t: 'link', target, c: label }];
        }
        case 'gvi':
            return [{ t: 'game', game: text(0), version: text(1) }];
        case 'feature': {
            const kind = text(0).toLowerCase();
            return [{ t: 'callout', kind: kind === 'warning' ? 'danger' : kind === 'important' ? 'warn' : 'info', c: tree(1) }];
        }
        case 'controls':
            return [{ t: 'kbd', keys: pos.map((_, i) => text(i)).filter(Boolean) }];
        case 'icon': {
            const m = text(0).match(/^(local|global|server)(argument|effect)$/i);
            return m ? [{ t: 'locality', v: `${m[1]} ${m[2]}`.toLowerCase() }] : [];
        }
        case 'wiki':
        case 'clr':
        case 'toc':
            return [];
        default:
            // unknown template: its positional arguments, inline
            return pos.flatMap((p, i): WNode[] => (i > 0 ? [{ t: 'text', v: ' ' }, ...toTree(p ?? [])] : toTree(p ?? [])));
    }
}

/** Put the code blocks back where `\u0001N\u0001` placeholders are. */
export function restoreCode(nodes: WNode[], blocks: string[]): WNode[] {
    const out: WNode[] = [];
    for (const node of nodes) {
        if (node.t === 'text' && node.v.includes('\u0001')) {
            node.v.split(/\u0001(\d+)\u0001/).forEach((part, i) => {
                if (i % 2 === 1) out.push({ t: 'codeblock', v: blocks[Number(part)] ?? '' });
                else if (part) out.push({ t: 'text', v: part });
            });
            continue;
        }
        if ('c' in node) node.c = restoreCode(node.c, blocks);
        if (node.t === 'list') node.items = node.items.map((item) => restoreCode(item, blocks));
        out.push(node);
    }
    return out;
}
