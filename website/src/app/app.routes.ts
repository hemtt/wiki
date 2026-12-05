import { Routes } from '@angular/router';
import { HomeComponent } from './pages/home.component';
import { BrowseComponent } from './pages/browse.component';
import { CommandComponent } from './pages/command.component';
import { FunctionComponent } from './pages/function.component';
import { EventComponent } from './pages/event.component';
import { StatusComponent } from './pages/status.component';
import { NotFoundComponent } from './pages/not-found.component';
import { VersionsComponent } from './pages/versions.component';
import { VersionComponent } from './pages/version.component';
import { TypesComponent } from './pages/types.component';
import { TypePageComponent } from './pages/type.component';
import { StringsComponent } from './pages/strings.component';
import { StringComponent } from './pages/string.component';
import { ConfigComponent } from './pages/config.component';

export const routes: Routes = [
    { path: '', component: HomeComponent, title: 'HEMTT Wiki' },
    { path: 'commands', component: BrowseComponent, data: { kind: 'c' }, title: 'Commands · HEMTT Wiki' },
    { path: 'commands/:key', component: CommandComponent },
    { path: 'functions', component: BrowseComponent, data: { kind: 'f' }, title: 'Functions · HEMTT Wiki' },
    { path: 'functions/:package/:name', component: FunctionComponent },
    { path: 'events', component: BrowseComponent, data: { kind: 'e' }, title: 'Event Handlers · HEMTT Wiki' },
    { path: 'events/:namespace/:id', component: EventComponent },
    { path: 'versions', component: VersionsComponent, title: 'Versions · HEMTT Wiki' },
    { path: 'versions/:game/:version', component: VersionComponent },
    { path: 'types', component: TypesComponent, title: 'Data types · HEMTT Wiki' },
    { path: 'types/:id', component: TypePageComponent },
    { path: 'strings', component: StringsComponent, title: 'Strings · HEMTT Wiki' },
    { path: 'strings/:id', component: StringComponent },
    { path: 'config', component: ConfigComponent, title: 'Config reference · HEMTT Wiki' },
    { path: 'config/:root', component: ConfigComponent, title: 'Config reference · HEMTT Wiki' },
    { path: 'status', component: StatusComponent, title: 'Parser status · HEMTT Wiki' },
    // links from the old site
    { path: 'command/:key', redirectTo: 'commands/:key' },
    { path: '**', component: NotFoundComponent },
];
