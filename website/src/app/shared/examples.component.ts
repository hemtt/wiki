import { Component, computed, input } from '@angular/core';
import { WikiTextComponent } from '../components/wiki-text/wiki-text.component';
import { CodeBlockComponent } from './code-block.component';
import { splitCode } from '../util/sqf';

/** Examples: wikitext with `<sqf>` blocks, or plain code (`code` set). */
@Component({
    selector: 'app-examples',
    standalone: true,
    imports: [WikiTextComponent, CodeBlockComponent],
    template: `
    <div class="space-y-4">
        @for (example of parts(); track $index) {
        <div class="space-y-2">
            @if (parts().length > 1) { <div class="text-xs font-semibold uppercase tracking-wider text-slate-500">Example {{ $index + 1 }}</div> }
            @for (part of example; track $index) {
                @if (part.code) { <app-code-block [code]="part.text" /> }
                @else { <div class="text-sm text-slate-700 dark:text-slate-300"><app-wiki-text [source]="part.text"></app-wiki-text></div> }
            }
        </div>
        }
    </div>`,
})
export class ExamplesComponent {
    readonly examples = input<string[] | undefined>([]);
    /** the examples are plain SQF, not wikitext */
    readonly code = input(false);
    readonly parts = computed(() =>
        (this.examples() ?? []).map((e) => (this.code() ? [{ code: true, text: e.trim() }] : splitCode(e))),
    );
}
