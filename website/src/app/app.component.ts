import { Component, HostListener, inject, signal } from '@angular/core';
import { NavigationEnd, Router, RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { filter } from 'rxjs';
import { DatePipe } from '@angular/common';
import { DataService } from './services/data.service';
import { SearchBoxComponent } from './shared/search-box.component';

@Component({
    selector: 'app-root',
    standalone: true,
    imports: [RouterOutlet, RouterLink, RouterLinkActive, SearchBoxComponent, DatePipe],
    template: `
    <div class="flex min-h-screen flex-col">
        <header class="sticky top-0 z-40 border-b border-zinc-800 bg-zinc-950/95 backdrop-blur">
            <!-- wide: logo, every link, search; narrower: logo, search, menu button; phones: the search on its own row -->
            <div class="mx-auto flex max-w-7xl flex-wrap items-center gap-x-4 gap-y-3 px-4 py-3 sm:flex-nowrap sm:px-6 xl:gap-x-6">
                <a routerLink="/" class="flex shrink-0 items-center gap-2 whitespace-nowrap text-lg font-bold text-white">
                    <span class="font-mono text-lime-400">&gt;_</span>HEMTT Wiki
                </a>
                <nav class="hidden items-center gap-1 text-sm xl:flex" aria-label="Main">
                    @for (link of nav; track link.path) {
                    <a [routerLink]="link.path" routerLinkActive="!bg-zinc-800 !text-lime-300"
                        class="whitespace-nowrap rounded-md px-3 py-1.5 text-zinc-300 hover:bg-zinc-800 hover:text-white">{{ link.label }}</a>
                    }
                </nav>
                <div class="order-last w-full min-w-0 sm:order-none sm:w-auto sm:flex-1 xl:ml-auto xl:max-w-sm">
                    <app-search-box />
                </div>
                <button type="button" (click)="menu.set(!menu())" [attr.aria-expanded]="menu()" aria-controls="main-menu"
                    class="ml-auto flex h-9 w-9 shrink-0 items-center justify-center rounded-md text-zinc-300 hover:bg-zinc-800 hover:text-white sm:ml-0 xl:hidden"
                    [attr.aria-label]="menu() ? 'Close menu' : 'Open menu'">
                    <svg viewBox="0 0 24 24" class="h-5 w-5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
                        @if (menu()) { <path d="M6 6l12 12M18 6L6 18" /> } @else { <path d="M4 7h16M4 12h16M4 17h16" /> }
                    </svg>
                </button>
            </div>
            @if (menu()) {
            <nav id="main-menu" class="border-t border-zinc-800 xl:hidden" aria-label="Main">
                <div class="mx-auto grid max-w-7xl grid-cols-2 gap-1 px-4 py-3 text-sm sm:grid-cols-4 sm:px-6">
                    @for (link of nav; track link.path) {
                    <a [routerLink]="link.path" routerLinkActive="!bg-zinc-800 !text-lime-300"
                        class="truncate rounded-md px-3 py-2 text-zinc-300 hover:bg-zinc-800 hover:text-white">{{ link.label }}</a>
                    }
                </div>
            </nav>
            }
        </header>

        <main class="mx-auto w-full max-w-7xl flex-1 px-4 py-8 sm:px-6">
            @if (data.error()) {
            <div class="card border-red-300 bg-red-50 p-4 text-red-800 dark:border-red-900 dark:bg-red-950 dark:text-red-200">{{ data.error() }}</div>
            } @else if (!data.loaded()) {
            <div class="flex justify-center py-24"><div class="h-10 w-10 animate-spin rounded-full border-2 border-zinc-300 border-t-lime-500"></div></div>
            } @else {
            <router-outlet />
            }
        </main>

        <footer class="border-t border-zinc-200 py-8 text-sm text-zinc-500 dark:border-zinc-800">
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
    /** the menu of narrow screens */
    readonly menu = signal(false);
    readonly nav = [
        { path: '/commands', label: 'Commands' },
        { path: '/functions', label: 'Functions' },
        { path: '/events', label: 'Event Handlers' },
        { path: '/types', label: 'Types' },
        { path: '/strings', label: 'Strings' },
        { path: '/config', label: 'Config' },
        { path: '/versions', label: 'Versions' },
    ];

    constructor() {
        inject(Router)
            .events.pipe(
                filter((e) => e instanceof NavigationEnd),
                takeUntilDestroyed(),
            )
            .subscribe(() => this.menu.set(false));
    }

    @HostListener('document:keydown.escape')
    closeMenu() {
        this.menu.set(false);
    }
}
