import { Component, computed, input } from '@angular/core';
import { WikiNodesComponent } from './wiki-nodes.component';
import { restoreCode, toTree, WNode } from './wiki-tree';

declare const Parser: any;

/**
 * Renders wikitext through wikiparser-node. `<sqf>` blocks become highlighted
 * code, also inside templates: they are swapped for placeholders before
 * parsing, so their `|` and `=` can't split a template's arguments.
 */
@Component({
    selector: 'app-wiki-text',
    standalone: true,
    imports: [WikiNodesComponent],
    template: `<app-wiki-nodes [nodes]="nodes()" />`,
})
export class WikiTextComponent {
    readonly source = input<string | null | undefined>('');

    readonly nodes = computed((): WNode[] => {
        const blocks: string[] = [];
        const text = (this.source() ?? '')
            .replace(/<sqf inline>([\s\S]*?)<\/sqf>/g, '<code>$1</code>')
            .replace(/<(sqf|syntaxhighlight)[^>]*>([\s\S]*?)<\/\1>/g, (_, _tag, code: string) => {
                blocks.push(code.replace(/^\n+|\s+$/g, ''));
                return `\u0001${blocks.length - 1}\u0001`;
            });
        try {
            return restoreCode(toTree(Parser.parse(text).childNodes), blocks);
        } catch {
            return [{ t: 'text', v: text }];
        }
    });
}
