import { Component, input } from '@angular/core';
import { RouterLink } from '@angular/router';

@Component({
    selector: 'app-not-found',
    standalone: true,
    imports: [RouterLink],
    template: `
    <div class="py-24 text-center">
        <p class="text-5xl font-bold text-slate-300 dark:text-slate-700">404</p>
        <h1 class="mt-4 text-xl font-semibold">No such {{ kind() }}</h1>
        <p class="mt-2 text-slate-500">It may have been renamed or removed from the wiki. Try the search above.</p>
        <a routerLink="/" class="btn mt-6 inline-block">Home</a>
    </div>`,
})
export class NotFoundComponent {
    readonly kind = input('page');
}
