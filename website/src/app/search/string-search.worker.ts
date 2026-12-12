/// <reference lib="webworker" />

import { FromPage, StringSearchHost } from './string-search';

/** Searches the stringtable keys off the page's thread: see `StringSearchHost`. */
const host = new StringSearchHost((message) => postMessage(message));
addEventListener('message', ({ data }: MessageEvent<FromPage>) => host.receive(data));
