import { Component, inject, input, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';

/** A `#` link to a part of the page; clicking also copies the link. */
@Component({
    selector: 'app-anchor',
    standalone: true,
    imports: [RouterLink],
    template: `<a [routerLink]="[]" [fragment]="id()" queryParamsHandling="preserve" (click)="copy()" class="anchor" [title]="copied() ? 'Link copied' : 'Link to this ' + label()">{{ copied() ? '✓' : '#' }}</a>`,
})
export class AnchorComponent {
    private router = inject(Router);
    private route = inject(ActivatedRoute);
    readonly id = input.required<string>();
    readonly label = input('section');
    readonly copied = signal(false);

    copy() {
        const tree = this.router.createUrlTree([], { relativeTo: this.route, fragment: this.id(), queryParamsHandling: 'preserve' });
        const url = `${location.origin}${location.pathname}#${this.router.serializeUrl(tree)}`;
        navigator.clipboard?.writeText(url).then(() => {
            this.copied.set(true);
            setTimeout(() => this.copied.set(false), 1500);
        });
    }
}
