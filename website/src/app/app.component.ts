import { Component, inject } from '@angular/core';
import { RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { DatePipe } from '@angular/common';
import { DataService } from './services/data.service';
import { SearchBoxComponent } from './shared/search-box.component';

@Component({
    selector: 'app-root',
    standalone: true,
    imports: [RouterOutlet, RouterLink, RouterLinkActive, SearchBoxComponent, DatePipe],
    template: `
    <div class="flex min-h-screen flex-col">
        <header class="sticky top-0 z-40 border-b border-slate-800 bg-slate-900/95 backdrop-blur">
            <div class="mx-auto flex max-w-7xl flex-wrap items-center gap-x-6 gap-y-3 px-4 py-3 sm:px-6">
                <a routerLink="/" class="flex items-center gap-2 text-lg font-bold text-white">
                    <span class="inline-block h-2.5 w-2.5 rounded-full bg-orange-500"></span>HEMTT Wiki
                </a>
                <nav class="flex items-center gap-1 text-sm">
                    @for (link of nav; track link.path) {
                    <a [routerLink]="link.path" routerLinkActive="!bg-slate-800 !text-white"
                        class="rounded-md px-3 py-1.5 text-slate-300 hover:bg-slate-800 hover:text-white">{{ link.label }}</a>
                    }
                </nav>
                <div class="order-last w-full md:order-none md:ml-auto md:w-96">
                    <app-search-box />
                </div>
            </div>
        </header>

        <main class="mx-auto w-full max-w-7xl flex-1 px-4 py-8 sm:px-6">
            @if (data.error()) {
            <div class="card border-red-300 bg-red-50 p-4 text-red-800 dark:border-red-900 dark:bg-red-950 dark:text-red-200">{{ data.error() }}</div>
            } @else if (!data.loaded()) {
            <div class="flex justify-center py-24"><div class="h-10 w-10 animate-spin rounded-full border-2 border-slate-300 border-t-orange-500"></div></div>
            } @else {
            <router-outlet />
            }
        </main>

        <footer class="border-t border-slate-200 py-8 text-sm text-slate-500 dark:border-slate-800">
            <div class="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-4 px-4 sm:px-6">
                <p>
                    Parsed from the <a class="link" href="https://community.bistudio.com/wiki" target="_blank" rel="noopener">BI Community Wiki</a>
                    and mod sources by <a class="link" href="https://github.com/hemtt/wiki" target="_blank" rel="noopener">hemtt/wiki</a>.
                    @if (data.index(); as index) { Updated {{ index.generated * 1000 | date: 'medium' }}. }
                </p>
                <a routerLink="/status" class="link">Parser status</a>
            </div>
        </footer>
    </div>`,
})
export class AppComponent {
    readonly data = inject(DataService);
    readonly nav = [
        { path: '/commands', label: 'Commands' },
        { path: '/functions', label: 'Functions' },
        { path: '/events', label: 'Event Handlers' },
    ];
}
