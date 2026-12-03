<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import { DropdownMenu } from 'bits-ui';
    import {
        ArrowDown,
        ArrowLeft,
        ArrowUp,
        Heart,
        MoreHorizontal,
        Music,
        Play,
        Plus,
        Shuffle,
    } from 'lucide-svelte';
    import { onMount, untrack } from 'svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import EmptyState from '../components/EmptyState.svelte';
    import PlayingBars from '../components/PlayingBars.svelte';
    import { isMobileViewport } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { Track } from '../types';

    interface Props {
        tracks?: Track[];
        title?: string;
        subtitle?: string;
        onBack?: () => void;
    }

    const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

    let { tracks, title = 'Canciones', subtitle, onBack }: Props = $props();

    type SortKey = 'title' | 'artist' | 'album' | 'year' | 'duration';
    let sortKey = $state<SortKey>('title');
    let sortDir = $state<'asc' | 'desc'>('asc');
    let scrollEl = $state<HTMLDivElement | null>(null);
    let isMobile = $state(isMobileViewport());

    const ROW_DESKTOP = 56;
    const ROW_MOBILE = 64;

    onMount(() => {
        if (typeof window === 'undefined' || !window.matchMedia) return;
        const mq = window.matchMedia('(max-width: 768px)');
        isMobile = mq.matches;
        const handler = (e: MediaQueryListEvent) => {
            isMobile = e.matches;
        };
        mq.addEventListener('change', handler);
        return () => mq.removeEventListener('change', handler);
    });

    let sourceTracks = $derived(tracks ?? appStore.filteredTracks);

    let sortedTracks = $derived.by(() => {
        const list = [...sourceTracks];
        const mul = sortDir === 'asc' ? 1 : -1;
        list.sort((a, b) => {
            switch (sortKey) {
                case 'title':
                    return collator.compare(a.title || a.fileName, b.title || b.fileName) * mul;
                case 'artist':
                    return collator.compare(formatTrackArtist(a), formatTrackArtist(b)) * mul;
                case 'album':
                    return collator.compare(a.albumTitle, b.albumTitle) * mul;
                case 'year':
                    return (a.year - b.year) * mul;
                case 'duration':
                    return (a.durationMs - b.durationMs) * mul;
            }
        });
        return list;
    });

    // One pass over the source list, not per row.
    let totalLabel = $derived.by(() => {
        let ms = 0;
        for (const t of sourceTracks) ms += t.durationMs > 0 ? t.durationMs : 0;
        const min = Math.round(ms / 60000);
        if (min < 60) return `${min} min`;
        const h = Math.floor(min / 60);
        return `${h} h ${min % 60} min`;
    });

    let currentId = $derived(appStore.playback.currentTrack?.id);
    let barsPaused = $derived(!appStore.playback.isPlaying || appStore.playback.isPaused);

    const virtualizer = createVirtualizer<HTMLDivElement, HTMLDivElement>({
        count: 0,
        getScrollElement: () => scrollEl,
        estimateSize: () => (isMobile ? ROW_MOBILE : ROW_DESKTOP),
        overscan: 6,
    });

    let lastCount = -1;
    let lastScrollEl: HTMLDivElement | null = null;
    let lastMobile = false;

    // CRITICAL: Never read $virtualizer as a dependency inside $effect — setOptions() writes to
    // the virtualizer store, which otherwise creates an infinite reactive scroll freeze in WebView2.
    $effect(() => {
        const count = sortedTracks.length;
        const el = scrollEl;
        const mobile = isMobile;
        if (count === lastCount && el === lastScrollEl && mobile === lastMobile) return;
        lastCount = count;
        lastScrollEl = el;
        lastMobile = mobile;
        untrack(() => {
            $virtualizer.setOptions({
                count,
                getScrollElement: () => el,
                estimateSize: () => (mobile ? ROW_MOBILE : ROW_DESKTOP),
            });
            $virtualizer.measure();
        });
    });

    function toggleSort(key: SortKey) {
        if (sortKey === key) {
            sortDir = sortDir === 'asc' ? 'desc' : 'asc';
        } else {
            sortKey = key;
            sortDir = 'asc';
        }
    }

    function playShuffled() {
        if (sortedTracks.length === 0) return;
        const idx = Math.floor(Math.random() * sortedTracks.length);
        if (!appStore.playback.isShuffled) appStore.toggleShuffle();
        void appStore.playTracks(sortedTracks, idx);
    }
</script>

{#snippet sortBtn(key: SortKey, label: string, right = false)}
    <button
        class="col-sort"
        class:col-right={right}
        class:active={sortKey === key}
        aria-label="Ordenar por {label.toLowerCase()}"
        onclick={() => toggleSort(key)}
    >
        <span>{label}</span>
        {#if sortKey === key}
            {#if sortDir === 'asc'}<ArrowUp size={12} />{:else}<ArrowDown size={12} />{/if}
        {/if}
    </button>
{/snippet}

<section class="tracks-view">
    <header class="hero">
        {#if onBack}
            <button class="back-btn" onclick={onBack}>
                <ArrowLeft size={16} />
                <span>Volver</span>
            </button>
        {/if}
        <h1>{title}</h1>
        {#if subtitle}
            <p class="sub">{subtitle}</p>
        {/if}
        <div class="hero-row">
            {#if sortedTracks.length > 0}
                <button
                    class="play-btn accent-transition"
                    aria-label="Reproducir todo"
                    onclick={() => void appStore.playTracks(sortedTracks, 0)}
                >
                    <Play size={20} fill="currentColor" />
                </button>
                <button class="shuffle-btn" title="Todo aleatorio" onclick={playShuffled}>
                    <Shuffle size={16} />
                    <span>Aleatorio</span>
                </button>
            {/if}
            <p class="meta tabular-num">
                <span>{sortedTracks.length.toLocaleString()} {sortedTracks.length === 1 ? 'canción' : 'canciones'}</span>
                {#if sortedTracks.length > 0}<span>{totalLabel}</span>{/if}
            </p>
        </div>
    </header>

    <div class="table-head">
        <span class="col-num">#</span>
        <div class="col-title head-pair">
            {@render sortBtn('title', 'Título')}
            {@render sortBtn('artist', 'Artista')}
        </div>
        {@render sortBtn('album', 'Álbum')}
        {@render sortBtn('year', 'Año', true)}
        {@render sortBtn('duration', 'Duración', true)}
        <span class="col-actions"></span>
    </div>

    {#if appStore.isLoadingLibrary}
        <div class="skeleton-list">
            {#each Array(10) as _, idx (idx)}
                <div class="skeleton-row"></div>
            {/each}
        </div>
    {:else if sortedTracks.length === 0}
        <div class="empty">
            <EmptyState
                title="No hay canciones en tu biblioteca"
                description="Agrega una carpeta de música para escanear e indexar tu colección."
                onaction={() => appStore.setSection('folders')}
            >
                {#snippet icon()}
                    <Music size={34} strokeWidth={1.3} />
                {/snippet}
            </EmptyState>
        </div>
    {:else}
        <div bind:this={scrollEl} class="virtual-scroll">
            <div class="virtual-inner" style="height: {$virtualizer.getTotalSize()}px;">
                {#each $virtualizer.getVirtualItems().filter((r) => r.index < sortedTracks.length) as row (row.key)}
                    {@const track = sortedTracks[row.index]}
                    {@const isCurrent = currentId === track.id}
                    <div
                        class="track-row"
                        class:current={isCurrent}
                        style="height: {row.size}px; transform: translate3d(0, {row.start}px, 0);"
                        role="button"
                        tabindex="0"
                        onclick={() => void appStore.playTracks(sortedTracks, row.index)}
                        oncontextmenu={(e) =>
                            appStore.openTrackContextMenu(e, track, sortedTracks)}
                        onkeydown={(e) => {
                            if (e.key === 'Enter' || e.key === ' ') {
                                e.preventDefault();
                                void appStore.playTracks(sortedTracks, row.index);
                            }
                        }}
                    >
                        <span class="col-num tabular-num">
                            {#if isCurrent}
                                <PlayingBars paused={barsPaused} />
                            {:else}
                                {row.index + 1}
                            {/if}
                        </span>
                        <div class="col-title">
                            <div class="thumb">
                                <CoverArt artworkId={track.artworkId} size={isMobile ? 48 : 40} rounded="sm" />
                                <span class="thumb-play" aria-hidden="true">
                                    {#if isCurrent && isMobile}
                                        <PlayingBars paused={barsPaused} />
                                    {:else}
                                        <Play size={16} fill="currentColor" />
                                    {/if}
                                </span>
                            </div>
                            <div class="title-stack">
                                <span class="title-text truncate">{track.title || track.fileName}</span>
                                <span class="artist-text truncate">{formatTrackArtist(track)}</span>
                            </div>
                        </div>
                        <span class="col-album truncate">{track.albumTitle || 'Álbum desconocido'}</span>
                        <span class="col-right col-year tabular-num">
                            {track.year > 0 ? track.year : '—'}
                        </span>
                        <span class="col-right col-dur tabular-num">
                            {formatDuration(track.durationMs)}
                        </span>
                        <div
                            class="col-actions"
                            role="presentation"
                            onclick={(e) => e.stopPropagation()}
                        >
                            <button
                                class="row-icon desktop-action love-btn"
                                class:loved={track.love === 1}
                                aria-label={track.love === 1 ? 'Quitar de Me gusta' : 'Agregar a Me gusta'}
                                onclick={() => void appStore.toggleTrackLove(track)}
                            >
                                <Heart
                                    size={15}
                                    fill={track.love === 1 ? 'currentColor' : 'none'}
                                />
                            </button>
                            {#if appStore.customPlaylists.length > 0}
                                <DropdownMenu.Root>
                                    <DropdownMenu.Trigger
                                        class="row-icon desktop-action hover-action"
                                        aria-label="Agregar a una lista"
                                    >
                                        <Plus size={16} />
                                    </DropdownMenu.Trigger>
                                    <DropdownMenu.Portal>
                                        <DropdownMenu.Content
                                            class="dopamine-menu-content"
                                            sideOffset={6}
                                            align="end"
                                        >
                                            {#each appStore.customPlaylists as pl (pl.id)}
                                                <DropdownMenu.Item
                                                    class="dopamine-menu-item truncate"
                                                    onSelect={() => {
                                                        appStore.addTrackToCustomPlaylist(
                                                            pl.id,
                                                            track.id,
                                                        );
                                                    }}
                                                >
                                                    + {pl.name}
                                                </DropdownMenu.Item>
                                            {/each}
                                        </DropdownMenu.Content>
                                    </DropdownMenu.Portal>
                                </DropdownMenu.Root>
                            {/if}
                            <button
                                class="row-icon more-btn hover-action"
                                aria-label="Opciones de la canción"
                                onclick={(e) =>
                                    appStore.openTrackContextMenu(e, track, sortedTracks)}
                            >
                                <MoreHorizontal size={18} />
                            </button>
                        </div>
                    </div>
                {/each}
            </div>
        </div>
    {/if}
</section>

<style>
    .tracks-view {
        display: flex;
        flex-direction: column;
        height: 100%;
        overflow: hidden;
        background: transparent;
        --gutter: 28px;
    }

    /* ── Hero band ───────────────────────────── */
    .hero {
        flex-shrink: 0;
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 28px var(--gutter) 20px;
        background: linear-gradient(
            180deg,
            var(--ambient) 0%,
            color-mix(in srgb, var(--ambient-2) 70%, transparent) 55%,
            transparent 100%
        );
    }

    .back-btn {
        align-self: flex-start;
        display: inline-flex;
        align-items: center;
        gap: 6px;
        min-height: 32px;
        margin: -6px 0 6px -8px;
        padding: 0 10px 0 8px;
        border-radius: 999px;
        color: var(--text-secondary);
        font-size: 13.5px;
        transition: color var(--dur-fast) ease, background-color var(--dur-fast) ease;
    }

    .back-btn:hover {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    h1 {
        margin: 0;
        font-size: 44px;
        line-height: 1.05;
        font-weight: 700;
        letter-spacing: -0.02em;
        color: var(--text-primary);
        overflow-wrap: break-word;
        min-width: 0;
    }

    .sub {
        margin: 0;
        font-size: 15px;
        color: var(--text-secondary);
    }

    .hero-row {
        display: flex;
        align-items: center;
        gap: 14px;
        margin-top: 14px;
        min-width: 0;
    }

    .play-btn {
        width: 52px;
        height: 52px;
        flex-shrink: 0;
        display: grid;
        place-items: center;
        border-radius: 50%;
        background: var(--accent-color);
        color: var(--color-on-accent);
        transition: background-color var(--dur-fast) ease, transform var(--dur-fast) var(--ease-out-quart);
    }

    .play-btn :global(svg) {
        transform: translateX(1px);
    }

    .play-btn:hover {
        background: var(--accent-color-hover);
        transform: scale(1.05);
    }

    .play-btn:active {
        transform: scale(0.96);
    }

    .shuffle-btn {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        height: 40px;
        padding: 0 16px;
        border-radius: 999px;
        border: 1px solid color-mix(in srgb, var(--text-primary) 22%, transparent);
        background: transparent;
        color: var(--text-primary);
        font-size: 13.5px;
        font-weight: 500;
        transition: background-color var(--dur-fast) ease, border-color var(--dur-fast) ease;
    }

    .shuffle-btn:hover {
        background: color-mix(in srgb, var(--text-primary) 8%, transparent);
        border-color: color-mix(in srgb, var(--text-primary) 40%, transparent);
    }

    .meta {
        margin: 0 0 0 auto;
        display: flex;
        gap: 16px;
        font-size: 13.5px;
        color: var(--text-secondary);
        white-space: nowrap;
    }

    /* ── Table ───────────────────────────────── */
    .table-head,
    .track-row {
        display: grid;
        grid-template-columns: 36px minmax(0, 2.4fr) minmax(0, 1.4fr) 52px 60px 96px;
        align-items: center;
        gap: 14px;
        padding: 0 12px;
    }

    .table-head {
        flex-shrink: 0;
        height: 36px;
        margin: 0 calc(var(--gutter) - 12px);
        font-size: 13px;
        color: var(--text-muted);
        border-bottom: 1px solid var(--border-subtle);
    }

    .head-pair {
        gap: 14px;
    }

    .col-sort {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        min-width: 0;
        color: inherit;
        text-align: left;
        transition: color var(--dur-fast) ease;
    }

    .col-sort:hover,
    .col-sort.active {
        color: var(--text-primary);
    }

    .col-right {
        justify-content: flex-end;
        text-align: right;
    }

    .col-num {
        display: flex;
        justify-content: flex-end;
        color: var(--text-muted);
        font-size: 13px;
    }

    .virtual-scroll {
        flex: 1;
        overflow-y: auto;
        position: relative;
        overflow-anchor: none;
        contain: strict;
        padding: 6px calc(var(--gutter) - 12px) 0;
    }

    .virtual-inner {
        position: relative;
        width: 100%;
    }

    .track-row {
        position: absolute;
        top: 0;
        left: 0;
        width: 100%;
        border-radius: var(--radius-md);
        cursor: pointer;
        contain: layout style paint;
        will-change: transform;
        transition: background-color var(--dur-fast) ease;
    }

    .track-row:hover {
        background: var(--bg-hover);
    }

    .track-row:active {
        background: var(--bg-active);
    }

    .track-row.current {
        background: var(--accent-soft);
    }

    .track-row.current .title-text,
    .track-row.current .col-num {
        color: var(--accent-text);
    }

    .col-title {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
    }

    .thumb {
        position: relative;
        flex-shrink: 0;
        border-radius: var(--cover-radius-sm);
        overflow: hidden;
    }

    .thumb-play {
        position: absolute;
        inset: 0;
        display: grid;
        place-items: center;
        background: color-mix(in srgb, var(--bg-primary) 55%, transparent);
        color: var(--text-primary);
        opacity: 0;
        transition: opacity var(--dur-fast) ease;
    }

    .track-row:hover .thumb-play,
    .track-row:focus-visible .thumb-play {
        opacity: 1;
    }

    .title-stack {
        display: flex;
        flex-direction: column;
        gap: 2px;
        min-width: 0;
        flex: 1;
    }

    .title-text {
        font-size: 15px;
        font-weight: 500;
        color: var(--text-primary);
    }

    .artist-text,
    .col-album {
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    .col-year,
    .col-dur {
        font-size: 13px;
        color: var(--text-muted);
    }

    .col-actions {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: 2px;
    }

    .col-actions :global(.row-icon) {
        width: 30px;
        height: 30px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        transition: color var(--dur-fast) ease, background-color var(--dur-fast) ease,
            opacity var(--dur-fast) ease;
    }

    .col-actions :global(.row-icon:hover) {
        background: var(--bg-active);
        color: var(--text-primary);
    }

    /* Actions stay out of the way until the row is hovered or focused; loved hearts always show. */
    .col-actions :global(.hover-action),
    .col-actions :global(.love-btn:not(.loved)) {
        opacity: 0;
    }

    .track-row:hover .col-actions :global(.row-icon),
    .track-row:focus-within .col-actions :global(.row-icon) {
        opacity: 1;
    }

    .col-actions :global(.row-icon.loved) {
        color: var(--color-love);
    }

    .skeleton-list {
        flex: 1;
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding: 12px var(--gutter);
    }

    .empty {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        padding: 32px;
        text-align: center;
    }

    @media (hover: none) {
        .col-actions :global(.hover-action) {
            opacity: 1;
        }
    }

    @media (max-width: 1000px) {
        .table-head,
        .track-row {
            grid-template-columns: 32px minmax(0, 2fr) minmax(0, 1fr) 60px 96px;
        }

        .col-year,
        .table-head > :global(.col-sort:nth-of-type(2)) {
            display: none;
        }
    }

    @media (max-width: 768px) {
        .tracks-view {
            --gutter: 16px;
            overflow-x: clip;
            max-width: 100%;
            min-width: 0;
        }

        .hero {
            padding: 20px var(--gutter) 14px;
        }

        h1 {
            font-size: 32px;
        }

        .hero-row {
            margin-top: 10px;
            gap: 10px;
        }

        .meta {
            flex-direction: column;
            align-items: flex-end;
            gap: 0;
            font-size: 13px;
        }

        .shuffle-btn {
            height: 44px;
        }

        .table-head {
            display: none;
        }

        .virtual-scroll {
            padding: 0 calc(var(--gutter) - 8px) 0;
        }

        .track-row {
            grid-template-columns: minmax(0, 1fr) 44px;
            gap: 4px;
            padding: 0 0 0 8px;
        }

        .col-num,
        .col-album,
        .col-year,
        .col-dur,
        .col-actions :global(.desktop-action) {
            display: none;
        }

        /* On mobile the cover carries the playing mark, since the number column is gone. */
        .track-row.current .thumb-play {
            opacity: 1;
            color: var(--accent-text);
        }

        .col-actions :global(.more-btn) {
            width: 44px;
            height: 44px;
            opacity: 1;
        }
    }
</style>
