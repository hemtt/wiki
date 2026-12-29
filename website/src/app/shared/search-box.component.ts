import { Component, ElementRef, HostListener, computed, inject, signal, viewChild } from '@angular/core';
import { Router } from '@angular/router';
import { DataService } from '../services/data.service';
import { Entry, KIND_LABEL, entryLink } from '../models';
import { KindBadgeComponent } from './kind-badge.component';
import { DevBadgeComponent } from './dev-badge.component';

/** The search in the header: everything, by name and summary. `/` or Ctrl+K focuses it. */
@Component({
    selector: 'app-search-box',
    standalone: true,
    imports: [DevBadgeComponent, KindBadgeComponent],
    template: `
    <div class="relative w-full">
        <input #input type="search" [value]="query()" (input)="onInput($any($event.target).value)"
            (focus)="open.set(true)" (keydown)="onKey($event)"
            placeholder="Search commands, functions, event handlers…"
            class="w-full rounded-lg border border-zinc-700 bg-zinc-800 px-4 py-2 pr-16 text-sm text-zinc-100 placeholder-zinc-400 focus:border-lime-500 focus:outline-none focus:ring-1 focus:ring-lime-500"
            aria-label="Search" />
        <kbd class="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 rounded border border-zinc-600 px-1.5 text-xs text-zinc-400">/</kbd>
        @if (open() && query().trim()) {
        <div class="absolute left-0 right-0 top-full z-50 mt-2 max-h-[70vh] overflow-y-auto rounded-xl border border-zinc-200 bg-white shadow-2xl dark:border-zinc-700 dark:bg-zinc-900">
            @for (entry of results(); track entry.f; let i = $index) {
            <button type="button" (mousedown)="go(entry)" (mouseenter)="active.set(i)"
                class="flex w-full items-start gap-3 px-4 py-2.5 text-left"
                [class.bg-zinc-100]="active() === i" [class.dark:bg-zinc-800]="active() === i">
                <app-kind-badge [entry]="entry" class="mt-0.5 shrink-0" />
                <span class="min-w-0">
                    <span class="flex items-center gap-2"><span class="truncate font-mono text-sm font-semibold text-zinc-900 dark:text-zinc-100">{{ entry.n }}</span><app-dev-badge [version]="entry.v" /></span>
                    <span class="block truncate text-xs text-zinc-500">{{ entry.s }}</span>
                </span>
            </button>
            } @empty {
            <p class="px-4 py-6 text-center text-sm text-zinc-500">Nothing matches “{{ query() }}”.</p>
            }
            @if (results().length > 0) {
            <div class="border-t border-zinc-200 px-4 py-2 text-xs text-zinc-500 dark:border-zinc-800">↑↓ to move · Enter to open · Esc to close</div>
            }
        </div>
        }
    </div>`,
})
export class SearchBoxComponent {
    private data = inject(DataService);
    private router = inject(Router);
    private input = viewChild.required<ElementRef<HTMLInputElement>>('input');

    readonly query = signal('');
    readonly open = signal(false);
    readonly active = signal(0);
    readonly results = computed(() => this.data.search(this.query(), undefined, 12));
    readonly kindLabel = KIND_LABEL;

    onInput(value: string) {
        this.query.set(value);
        this.active.set(0);
        this.open.set(true);
    }

    onKey(event: KeyboardEvent) {
        const count = this.results().length;
        if (event.key === 'ArrowDown') {
            this.active.set(Math.min(this.active() + 1, count - 1));
            event.preventDefault();
        } else if (event.key === 'ArrowUp') {
            this.active.set(Math.max(this.active() - 1, 0));
            event.preventDefault();
        } else if (event.key === 'Enter') {
            const entry = this.results()[this.active()];
            if (entry) this.go(entry);
        } else if (event.key === 'Escape') {
            this.open.set(false);
            this.input().nativeElement.blur();
        }
    }

    go(entry: Entry) {
        this.router.navigate(entryLink(entry));
        this.open.set(false);
        this.query.set('');
        this.input().nativeElement.blur();
    }

    @HostListener('document:keydown', ['$event'])
    focusShortcut(event: KeyboardEvent) {
        const target = event.target as HTMLElement;
        const typing = ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
        if ((event.key === '/' && !typing) || (event.key === 'k' && (event.ctrlKey || event.metaKey))) {
            event.preventDefault();
            this.input().nativeElement.focus();
        }
    }

    @HostListener('document:click', ['$event'])
    close(event: MouseEvent) {
        if (!this.input().nativeElement.parentElement?.contains(event.target as Node)) this.open.set(false);
    }
}
