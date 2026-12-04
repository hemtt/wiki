/** A piece of highlighted SQF. */
export interface Token {
    text: string;
    kind: 'plain' | 'comment' | 'string' | 'number' | 'local' | 'macro' | 'word';
}

const NUMBER = /^(0x[0-9a-fA-F]+|\$[0-9a-fA-F]+|\d+(\.\d+)?([eE][-+]?\d+)?|\.\d+)/;
const WORD = /^[A-Za-z_][A-Za-z0-9_]*/;

/** Split SQF into tokens for highlighting. Never fails: unknown text is plain. */
export function tokenize(code: string): Token[] {
    const tokens: Token[] = [];
    let rest = code;
    let lineStart = true;
    const push = (text: string, kind: Token['kind']) => {
        const last = tokens[tokens.length - 1];
        if (last && last.kind === kind && kind === 'plain') last.text += text;
        else tokens.push({ text, kind });
    };
    while (rest.length > 0) {
        let m: RegExpMatchArray | null;
        if (lineStart && /^[ \t]*#/.test(rest)) {
            const end = rest.indexOf('\n');
            const line = end === -1 ? rest : rest.slice(0, end);
            push(line, 'macro');
            rest = rest.slice(line.length);
            continue;
        }
        if (rest.startsWith('//')) {
            const end = rest.indexOf('\n');
            const text = end === -1 ? rest : rest.slice(0, end);
            push(text, 'comment');
            rest = rest.slice(text.length);
        } else if (rest.startsWith('/*')) {
            const end = rest.indexOf('*/', 2);
            const text = end === -1 ? rest : rest.slice(0, end + 2);
            push(text, 'comment');
            rest = rest.slice(text.length);
        } else if (rest[0] === '"' || rest[0] === "'") {
            const quote = rest[0];
            let i = 1;
            while (i < rest.length) {
                if (rest[i] === quote) {
                    // "" inside a string is an escaped quote
                    if (rest[i + 1] === quote) {
                        i += 2;
                        continue;
                    }
                    i++;
                    break;
                }
                i++;
            }
            push(rest.slice(0, i), 'string');
            rest = rest.slice(i);
        } else if ((m = rest.match(NUMBER)) && !/[A-Za-z_]/.test(tokens[tokens.length - 1]?.text.slice(-1) ?? '')) {
            push(m[0], 'number');
            rest = rest.slice(m[0].length);
        } else if ((m = rest.match(WORD))) {
            push(m[0], m[0].startsWith('_') ? 'local' : 'word');
            rest = rest.slice(m[0].length);
        } else {
            push(rest[0], 'plain');
            rest = rest.slice(1);
        }
        lineStart = tokens[tokens.length - 1].text.endsWith('\n');
    }
    return tokens;
}

/**
 * Split wikitext into prose and code: `<sqf>...</sqf>` and
 * `<syntaxhighlight>...</syntaxhighlight>` blocks become code.
 */
export function splitCode(wikitext: string): { code: boolean; text: string }[] {
    const parts: { code: boolean; text: string }[] = [];
    const re = /<(sqf|syntaxhighlight)([^>]*)>([\s\S]*?)<\/\1>/g;
    let last = 0;
    let m: RegExpExecArray | null;
    while ((m = re.exec(wikitext))) {
        const inline = /\binline\b/.test(m[2]);
        if (inline) continue;
        if (m.index > last) parts.push({ code: false, text: wikitext.slice(last, m.index) });
        parts.push({ code: true, text: m[3].replace(/^\n+|\s+$/g, '') });
        last = m.index + m[0].length;
    }
    if (last < wikitext.length) parts.push({ code: false, text: wikitext.slice(last) });
    return parts.filter((p) => p.code || p.text.trim().length > 0);
}
