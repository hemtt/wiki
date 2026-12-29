import { Command } from 'src/bindings/Command';
import { Locality } from 'src/bindings/Locality';
import { ParamItem } from 'src/bindings/ParamItem';
import { Since } from 'src/bindings/Since';
import { Syntax } from 'src/bindings/Syntax';

/** `c` command, `f` function, `e` event handler */
export type Kind = 'c' | 'f' | 'e';

/** One line of `index.json` (short keys: the index has ~10k entries). */
export interface Entry {
    k: Kind;
    /** name */
    n: string;
    /** id in the route */
    i: string;
    /** data file under assets/data */
    f: string;
    /** package (functions) or namespace (event handlers) */
    p?: string;
    /** groups, or a mod function's component */
    g?: string[];
    /** plain-text summary */
    s: string;
    /** earliest game and version, `arma3 2.18` */
    v?: string;
    /** `i` internal, `s` scheduled */
    x?: string;
}

export interface Package {
    id: string;
    name: string;
    url: string;
    commit?: string | null;
    count: number;
    public?: number;
}

export interface Namespace {
    id: string;
    name: string;
    commands: string[];
    count: number;
}

export interface IndexData {
    generated: number;
    /** the released version of Arma 3: later ones are on the development branch */
    game_version: string;
    counts: { commands: number; functions: number; events: number; strings?: number; config?: number };
    packages: Package[];
    namespaces: Namespace[];
    entries: Entry[];
}

export interface CommandDetail extends Command {
    key: string;
    event_namespaces: string[];
    referenced_by: string[];
}

export interface FunctionDetail {
    name: string;
    desc?: string;
    syntax: Syntax[];
    groups?: string[];
    argument_loc?: Locality;
    effect_loc?: Locality;
    since?: Since | null;
    examples?: string[];
    see_also?: string[];
    public: boolean;
    scheduled?: boolean;
    source?: string;
    package: string;
    referenced_by: string[];
}

export interface EventDetail {
    id: string;
    desc: string;
    params: ParamItem[];
    since?: Since | null;
    argument_loc: Locality;
    effect_loc: Locality;
    examples?: string[];
    namespace: string;
    commands: string[];
}

/** A line of `config/index.json`. */
export interface ConfigIndexEntry {
    name: string;
    page: string;
    count: number;
}

export interface StatusData {
    commands: { passed: number; partial: string[]; failed: Record<string, string[]> };
    functions: { passed: number; partial: string[]; failed: Record<string, string[]> };
    events: { passed: number; failed: string[] };
    mod_commits: Record<string, string>;
    updated_version?: string | null;
}

export const KIND_LABEL: Record<Kind, string> = { c: 'Command', f: 'Function', e: 'Event Handler' };
export const KIND_PATH: Record<Kind, string> = { c: 'commands', f: 'functions', e: 'events' };

/** The router link of an entry. */
export function entryLink(entry: Entry): string[] {
    switch (entry.k) {
        case 'c':
            return ['/commands', entry.i];
        case 'f':
            return ['/functions', entry.p ?? '', entry.i];
        case 'e':
            return ['/events', entry.p ?? '', entry.i];
    }
}

/** `arma3 2.18` -> `Arma 3 2.18` */
export function sinceLabel(v?: string): string {
    if (!v) return '';
    const [game, version] = v.split(' ');
    return `${GAME_SHORT[game] ?? game} ${version}`;
}

/** Whether version `a` is later than `b` (`2.24`, `2.22`). */
export function isLater(a: string, b: string): boolean {
    const [aMajor, aMinor = 0] = a.split('.').map(Number);
    const [bMajor, bMinor = 0] = b.split('.').map(Number);
    return aMajor !== bMajor ? aMajor > bMajor : aMinor > bMinor;
}

export const GAME_SHORT: Record<string, string> = {
    ofp: 'OFP',
    ofpe: 'OFP:E',
    arma1: 'ArmA',
    arma2: 'Arma 2',
    arma2oa: 'Arma 2: OA',
    tkoh: 'TKOH',
    arma3: 'Arma 3',
    argo: 'Argo',
};

/** `versions.json`: each game's versions, newest first. */
export interface VersionGame {
    id: string;
    versions: { v: string; n: number; f: string }[];
}

/** One thing a version introduced. */
export interface VersionItem {
    /** index of the entry in `index.json` */
    e: number;
    what: 'entry' | 'syntax' | 'param' | 'value';
    detail?: string;
}

/** `types.json`: how many entries take and return each type. */
export type TypeCounts = Record<string, { accepts: number; returns: number; f: string }>;

export interface TypeUsage {
    accepts: number[];
    returns: number[];
}

export const GAME_NAME: Record<string, string> = {
    ofp: 'Operation Flashpoint',
    ofpe: 'Operation Flashpoint: Elite',
    arma1: 'ArmA: Armed Assault',
    arma2: 'Arma 2',
    arma2oa: 'Arma 2: Operation Arrowhead',
    tkoh: 'Take On Helicopters',
    arma3: 'Arma 3',
    argo: 'Argo',
};

/** `strings/index.json`: [id, English, source index, bucket] per key. */
export interface StringsIndex {
    sources: { source: string; dlc?: string | null; count: number }[];
    keys: [string, string, number, number][];
}

/** `strings/search.json`: per language, every key's full text in the order of the index's keys; blank where it is the English text. */
export type StringsSearch = Record<string, string[]>;

/** One key of a `strings/b/<bucket>.json`. */
export interface StringKey {
    id: string;
    package?: string | null;
    container?: string | null;
    text: Record<string, string>;
    source: string;
    dlc?: string | null;
}
