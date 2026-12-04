import { Component, computed, input } from '@angular/core';
import { WikiTextComponent } from '../components/wiki-text/wiki-text.component';
import { CodeBlockComponent } from './code-block.component';
import { splitCode } from '../util/sqf';
import { AnchorComponent } from './anchor.component';

/** Examples: wikitext with `<sqf>` blocks, or plain code (`code` set). */
@Component({
    selector: 'app-examples',
    standalone: true,
    imports: [WikiTextComponent, CodeBlockComponent, AnchorComponent],
    template: `
    <div class="space-y-6">
        @for (example of parts(); track $index) {
        <div class="group scroll-mt-24 space-y-2" [id]="'example-' + ($index + 1)">
            <div class="section-label">Example {{ $index + 1 }}<app-anchor [id]="'example-' + ($index + 1)" label="example" /></div>
            @for (part of example; track $index) {
                @if (part.code) { <app-code-block [code]="part.text" /> }
                @else { <div class="text-sm text-zinc-700 dark:text-zinc-300"><app-wiki-text [source]="part.text"></app-wiki-text></div> }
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
