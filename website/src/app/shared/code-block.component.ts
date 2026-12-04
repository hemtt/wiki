import { Component, computed, inject, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { DataService } from '../services/data.service';
import { entryLink } from '../models';
import { tokenize } from '../util/sqf';

/** SQF with highlighting; commands and functions link to their pages. */
@Component({
    selector: 'app-code-block',
    standalone: true,
    imports: [RouterLink],
    template: `<pre class="code-block"><code>@for (t of tokens(); track $index) {@if (t.link) {<a [routerLink]="t.link" [class]="t.cls" [title]="t.title">{{ t.text }}</a>} @else {<span [class]="t.cls">{{ t.text }}</span>}}</code></pre>`,
})
export class CodeBlockComponent {
    private data = inject(DataService);
    readonly code = input.required<string>();

    readonly tokens = computed(() =>
        tokenize(this.code()).map((t) => {
            if (t.kind === 'word') {
                const entry = this.data.resolve(t.text);
                if (entry) {
                    return {
                        text: t.text,
                        cls: entry.k === 'c' ? 'tok-command' : 'tok-function',
                        link: entryLink(entry),
                        title: entry.s,
                    };
                }
            }
            return { text: t.text, cls: `tok-${t.kind}`, link: null, title: '' };
        }),
    );
}
