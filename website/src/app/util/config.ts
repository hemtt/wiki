import { ConfigProperty } from 'src/bindings/ConfigProperty';
import { ConfigReference } from 'src/bindings/ConfigReference';

/** The same rules as `ConfigProperty::matches` and `ConfigType::accepts` in the model crate. */

export function isPattern(p: ConfigProperty): boolean {
    return p.name.includes('...');
}

/** `...` matches any text (also none). */
function glob(pattern: string, text: string): boolean {
    const parts = pattern.split('...');
    const first = parts.shift() ?? '';
    if (!text.startsWith(first)) return false;
    let rest = text.slice(first.length);
    for (let i = 0; i < parts.length; i++) {
        const part = parts[i];
        if (i === parts.length - 1) return rest.length >= part.length && rest.endsWith(part);
        const at = rest.indexOf(part);
        if (at === -1) return false;
        rest = rest.slice(at + part.length);
    }
    return rest.length === 0;
}

export function matches(p: ConfigProperty, name: string): boolean {
    const n = name.replace(/\[\]$/, '').toLowerCase();
    if (p.name.toLowerCase() === n || (p.examples ?? []).some((e) => e.toLowerCase() === n)) return true;
    return isPattern(p) && glob(p.name.toLowerCase(), n);
}

export function lookup(ref: ConfigReference, name: string): ConfigProperty[] {
    return ref.properties.filter((p) => matches(p, name));
}

export type Value = { kind: 'number' } | { kind: 'string'; text: string; quoted: boolean } | { kind: 'array' };

export function isArrayType(type: string): boolean {
    return type.startsWith('Array');
}

export function accepts(type: string, value: Value): boolean {
    if (type === 'Unknown' || type === 'Anything') return true;
    if (isArrayType(type)) return value.kind === 'array';
    switch (value.kind) {
        case 'number':
            return type === 'Integer' || type === 'Float' || type === 'Boolean';
        case 'string':
            if (type === 'String') return true;
            if (type === 'Boolean' && /^(true|false)$/i.test(value.text)) return true;
            // a quoted expression is evaluated for numbers: "2 * 3"
            if ((type === 'Integer' || type === 'Float') && value.quoted && /^[\d\s.+\-*/()]+$/.test(value.text)) return true;
            return false;
        default:
            return false;
    }
}

/** One statement of a class body. */
export interface Statement {
    line: number;
    name: string;
    /** `name[] =` */
    array: boolean;
    /** `+=` */
    append: boolean;
    value?: Value;
    /** `class name {...}`: the statements inside */
    body?: Statement[];
}

export interface ParseResult {
    statements: Statement[];
    errors: { line: number; message: string }[];
}

/**
 * A small config parser for a class body or a whole `class CfgVehicles {...}`:
 * properties, arrays and classes. Preprocessor lines are skipped and macros
 * are not expanded.
 */
export function parseConfig(text: string): ParseResult {
    let pos = 0;
    const errors: ParseResult['errors'] = [];
    const lineAt = (at: number) => text.slice(0, at).split('\n').length;

    const skip = () => {
        for (;;) {
            while (pos < text.length && /\s/.test(text[pos])) pos++;
            // a comment, or a preprocessor line (`#include`, `#define`)
            if (text.startsWith('//', pos) || text[pos] === '#') {
                const end = text.indexOf('\n', pos);
                pos = end === -1 ? text.length : end + 1;
            } else if (text.startsWith('/*', pos)) {
                const end = text.indexOf('*/', pos + 2);
                pos = end === -1 ? text.length : end + 2;
            } else return;
        }
    };
    const word = () => {
        const m = /^[A-Za-z_][\w]*/.exec(text.slice(pos));
        if (!m) return null;
        pos += m[0].length;
        return m[0];
    };
    /** to the next `;` (or the end of the line) after an error */
    const recover = () => {
        while (pos < text.length && text[pos] !== ';' && text[pos] !== '\n') pos++;
        pos++;
    };
    const value = (): Value | null => {
        skip();
        if (text[pos] === '{') {
            pos++;
            let depth = 1;
            let quoted = false;
            while (pos < text.length && depth > 0) {
                const c = text[pos];
                if (c === '"') quoted = !quoted;
                else if (!quoted && c === '{') depth++;
                else if (!quoted && c === '}') depth--;
                pos++;
            }
            return depth === 0 ? { kind: 'array' } : null;
        }
        if (text[pos] === '"') {
            let out = '';
            pos++;
            while (pos < text.length) {
                if (text[pos] === '"') {
                    if (text[pos + 1] === '"') {
                        out += '"';
                        pos += 2;
                        continue;
                    }
                    pos++;
                    return { kind: 'string', text: out, quoted: true };
                }
                out += text[pos++];
            }
            return null;
        }
        const start = pos;
        while (pos < text.length && text[pos] !== ';' && text[pos] !== '\n' && text[pos] !== '}') pos++;
        const raw = text.slice(start, pos).trim();
        if (!raw) return null;
        if (/^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(raw) || /^0x[0-9a-f]+$/i.test(raw)) return { kind: 'number' };
        return { kind: 'string', text: raw, quoted: false };
    };

    const body = (inner: boolean): Statement[] => {
        const out: Statement[] = [];
        for (;;) {
            skip();
            if (pos >= text.length) {
                if (inner) errors.push({ line: lineAt(pos), message: 'Missing `};` at the end of a class' });
                return out;
            }
            if (text[pos] === '}') {
                if (!inner) {
                    errors.push({ line: lineAt(pos), message: 'Unexpected `}`' });
                    pos++;
                    continue;
                }
                pos++;
                skip();
                if (text[pos] === ';') pos++;
                else errors.push({ line: lineAt(pos), message: 'Missing `;` after `}`' });
                return out;
            }
            const at = pos;
            const name = word();
            if (!name) {
                errors.push({ line: lineAt(at), message: `Unexpected \`${text[pos]}\`` });
                recover();
                continue;
            }
            skip();
            if (name === 'class') {
                const className = word();
                if (!className) {
                    errors.push({ line: lineAt(at), message: 'A class needs a name' });
                    recover();
                    continue;
                }
                skip();
                if (text[pos] === ':') {
                    pos++;
                    skip();
                    word();
                    skip();
                }
                if (text[pos] === ';') {
                    pos++;
                    out.push({ line: lineAt(at), name: className, array: false, append: false });
                    continue;
                }
                if (text[pos] !== '{') {
                    errors.push({ line: lineAt(pos), message: `Expected \`{\` after \`class ${className}\`` });
                    recover();
                    continue;
                }
                pos++;
                out.push({ line: lineAt(at), name: className, array: false, append: false, body: body(true) });
                continue;
            }
            const array = text.startsWith('[]', pos);
            if (array) {
                pos += 2;
                skip();
            }
            const append = text.startsWith('+=', pos);
            if (append) pos += 2;
            else if (text[pos] === '=') pos++;
            else {
                errors.push({ line: lineAt(pos), message: `Expected \`=\` after \`${name}\`` });
                recover();
                continue;
            }
            const v = value();
            if (!v) {
                errors.push({ line: lineAt(at), message: `\`${name}\` has no value` });
                recover();
                continue;
            }
            skip();
            if (text[pos] === ';') pos++;
            else errors.push({ line: lineAt(pos), message: `Missing \`;\` after \`${name}\`` });
            out.push({ line: lineAt(at), name, array, append, value: v });
        }
    };
    return { statements: body(false), errors };
}

export type Severity = 'ok' | 'warn' | 'error';

export interface Finding {
    line: number;
    name: string;
    severity: Severity;
    message: string;
    /** the property it matched, for a link */
    property?: ConfigProperty;
}

/**
 * Check the statements against a reference. Properties of nested classes are
 * checked only for their types: which subclass documents them is not known.
 */
export function check(ref: ConfigReference, statements: Statement[], nested = false): Finding[] {
    const findings: Finding[] = [];
    for (const s of statements) {
        if (s.body) {
            findings.push(...check(ref, s.body, true));
            continue;
        }
        if (!s.value) continue;
        const name = s.name + (s.array ? '[]' : '');
        const found = lookup(ref, s.name).filter((p) => p.type !== 'Class');
        if (found.length === 0) {
            if (!nested) {
                const hint = suggest(ref, s.name);
                findings.push({ line: s.line, name, severity: 'warn', message: `Not documented${hint ? `; did you mean \`${hint}\`?` : ''}` });
            }
            continue;
        }
        const types = [...new Set(found.map((p) => p.type))];
        const best = found.find((p) => fits(p.type, s)) ?? found[0];
        if (s.value.kind === 'string' && !s.value.quoted && /^[A-Z][A-Z0-9_]*(\(.*\))?$/.test(s.value.text)) {
            findings.push({ line: s.line, name, severity: 'ok', message: `${types.join(' or ')}; \`${s.value.text}\` looks like a macro, not checked`, property: best });
        } else if (found.some((p) => fits(p.type, s))) {
            findings.push({ line: s.line, name, severity: 'ok', message: best.type, property: best });
        } else {
            findings.push({ line: s.line, name, severity: 'error', message: problem(types, s), property: best });
        }
    }
    return findings;
}

function fits(type: string, s: Statement): boolean {
    if (!s.value) return true;
    if (type === 'Unknown' || type === 'Anything') return true;
    if (isArrayType(type) !== s.array) return false;
    if (s.append && !s.array) return false;
    return accepts(type, s.value);
}

function problem(types: string[], s: Statement): string {
    const expected = types.join(' or ');
    const arrays = types.filter(isArrayType);
    if (arrays.length === types.length && !s.array) return `${expected}: write \`${s.name}[] = {...}\``;
    if (arrays.length === 0 && s.array) return `${expected}, not an array: write \`${s.name} = ...\``;
    const got = s.value?.kind === 'array' ? 'an array' : s.value?.kind === 'number' ? 'a number' : 'a string';
    return `Expected ${expected}, got ${got}`;
}

/** A documented name close to an unknown one: a different case, or a typo. */
function suggest(ref: ConfigReference, name: string): string | undefined {
    const lower = name.toLowerCase();
    let best: { name: string; d: number } | undefined;
    const names = ref.properties.flatMap((p) => (isPattern(p) ? p.examples ?? [] : [p.name]));
    for (const n of names) {
        const d = distance(lower, n.toLowerCase());
        if (d <= Math.max(1, Math.floor(name.length / 6)) && (!best || d < best.d)) best = { name: n, d };
    }
    return best?.name;
}

function distance(a: string, b: string): number {
    if (Math.abs(a.length - b.length) > 3) return 99;
    let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
    for (let i = 1; i <= a.length; i++) {
        const row = [i];
        for (let j = 1; j <= b.length; j++) {
            row[j] = Math.min(prev[j] + 1, row[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
        }
        prev = row;
    }
    return prev[b.length];
}
