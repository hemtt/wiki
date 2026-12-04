import { Component, computed, input } from '@angular/core';
import { WikiNodesComponent } from './wiki-nodes.component';
import { CodeBlockComponent } from 'src/app/shared/code-block.component';
import { splitCode } from 'src/app/util/sqf';
import { toTree, WNode } from './wiki-tree';

declare const Parser: any;

/** Renders wikitext: `<sqf>` blocks as highlighted code, the rest through wikiparser-node. */
@Component({
    selector: 'app-wiki-text',
    standalone: true,
    imports: [WikiNodesComponent, CodeBlockComponent],
    template: `@for (part of parts(); track $index) {@if (part.code) {<app-code-block class="my-3 block" [code]="part.text" />} @else {<app-wiki-nodes [nodes]="part.nodes" />}}`,
})
export class WikiTextComponent {
    readonly source = input<string | null | undefined>('');

    readonly parts = computed(() =>
        splitCode(this.source() ?? '').map((part) => {
            if (part.code) return { code: true, text: part.text, nodes: [] as WNode[] };
            // <sqf inline> is not a tag the parser knows
            const text = part.text.replace(/<sqf inline>([\s\S]*?)<\/sqf>/g, '<code>$1</code>');
            let nodes: WNode[];
            try {
                nodes = toTree(Parser.parse(text).childNodes);
            } catch {
                nodes = [{ t: 'text', v: text }];
            }
            return { code: false, text: '', nodes };
        }),
    );
}
