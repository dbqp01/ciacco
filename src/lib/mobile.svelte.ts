import { MediaQuery } from 'svelte/reactivity';

/** Reactive `(max-width: 768px)` query: read `.current` from a derived/effect/template. */
export const mobileViewport = new MediaQuery('(max-width: 768px)');
