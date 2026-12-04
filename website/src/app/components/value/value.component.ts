import { Component, Input } from '@angular/core';
import { Value } from 'src/bindings/Value';
import { TypeComponent } from '../type/type.component';
import { WikiTextComponent } from "../wiki-text/wiki-text.component";
import { SinceComponent } from 'src/app/shared/since.component';

@Component({
    selector: 'app-value',
    standalone: true,
    imports: [TypeComponent, WikiTextComponent, SinceComponent],
    templateUrl: './value.component.html',
})
export class ValueComponent {
    @Input() value!: Value;

    get isString(): boolean {
        return typeof this.value === 'string';
    }

    get getType(): string {
        if (!this.value) return '';
        if (typeof this.value === 'string') {
            return this.value;
        } else if (typeof this.value === 'object') {
            return Object.keys(this.value)[0];
        }
        return '';
    }
}

