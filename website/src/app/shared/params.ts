import { Arg } from 'src/bindings/Arg';
import { Param } from 'src/bindings/Param';
import { ParamItem } from 'src/bindings/ParamItem';

export interface FlatParam extends ParamItem {
    /** part of a repeated group (`[a1, a2, ...]`) */
    repeated?: boolean;
    /** nesting depth inside arrays */
    depth: number;
}

/** Every parameter item of a syntax side, in order. */
export function flatten(param: Param | null | undefined, depth = 0, repeated = false): FlatParam[] {
    if (!param) return [];
    if ('Item' in param) return [{ ...param.Item, depth, repeated }];
    if ('Array' in param) return param.Array.flatMap((p) => flatten(p, depth, repeated));
    if ('Infinite' in param) return param.Infinite.flatMap((p) => flatten(p, depth, true));
    return [];
}

function escape(text: string): string {
    return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

/** An argument of a call as HTML: names in `<span class="sig-arg">`. */
export function argHtml(arg: Arg): string {
    if (typeof arg === 'string') {
        return `<span class="sig-arg">${escape(arg)}</span>`;
    }
    if (Array.isArray(arg)) {
        return `[${arg.map(argHtml).join(', ')}]`;
    }
    // { Item: "x" } / { Array: [...] } / { InfiniteItem: ... } / { InfiniteFlat: [...] }
    const obj = arg as Record<string, any>;
    if ('Item' in obj) return argHtml(obj['Item']);
    if ('Array' in obj) return `[${(obj['Array'] as Arg[]).map(argHtml).join(', ')}]`;
    if ('InfiniteItem' in obj) return `${argHtml(obj['InfiniteItem'])}, ...`;
    if ('InfiniteFlat' in obj) return `${(obj['InfiniteFlat'] as Arg[]).map(argHtml).join(', ')}, ...`;
    return '';
}

export function nameHtml(name: string): string {
    return `<span class="sig-name">${escape(name)}</span>`;
}

/** A syntax side as HTML, from its parameters: repeated ones end in `...`. */
export function paramHtml(param: Param): string {
    if ('Item' in param) return `<span class="sig-arg">${escape(param.Item.name)}</span>`;
    if ('Array' in param) return `[${param.Array.map(paramHtml).join(', ')}]`;
    if ('Infinite' in param) return `${param.Infinite.map(paramHtml).join(', ')}, ...`;
    return '';
}
