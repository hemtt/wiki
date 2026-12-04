import { Component, computed, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { TYPES, typeId } from 'src/app/util/types';

/** A type name, linked to its type page. */
@Component({
    selector: 'app-type',
    standalone: true,
    imports: [RouterLink],
    template: `@if (id(); as id) {<a [routerLink]="['/types', id]" class="type-link" [title]="summary()">{{ label() }}</a>} @else {<span class="type-link">{{ type() }}</span>}`,
})
export class TypeComponent {
    readonly type = input.required<string>();
    /** text to show instead of the type's name */
    readonly text = input<string>();

    readonly id = computed(() => typeId(this.type()));
    readonly label = computed(() => this.text() ?? TYPES[this.id() ?? '']?.name ?? this.type());
    readonly summary = computed(() => TYPES[this.id() ?? '']?.summary ?? '');
}
