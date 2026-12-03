<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import { DropdownMenu } from 'bits-ui';
    import {
        ArrowDown,
        ArrowUp,
        FolderPlus,
        Heart,
        MoreVertical,
        Music,
        Play,
        Plus,
        Shuffle,
    } from 'lucide-svelte';
    import { onMount, untrack } from 'svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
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

    let { tracks, title = 'Tracks', subtitle, onBack }: Props = $props();

    type SortKey = 'title' | 'artist' | 'album' | 'year' | 'duration';
    let sortKey = $state<SortKey>('title');
    let sortDir = $state<'asc' | 'desc'>('asc');
    let scrollEl = $state<HTMLDivElement | null>(null);
    let isMobile = $state(isMobileViewport());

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

    const virtualizer = createVirtualizer<HTMLDivElement, HTMLDivElement>({
        count: 0,
        getScrollElement: () => scrollEl,
        estimateSize: () => (isMobile ? 56 : 44),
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
                estimateSize: () => (mobile ? 56 : 44),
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

<section class="tracks-view">
    <div class="view-header">
        <div class="heading-left">
            {#if onBack}
                <button class="back-btn" onclick={onBack}>← Back</button>
            {/if}
            <div class="title-group">
                <span class="count-accent tabular-num">{sortedTracks.length.toLocaleString()}</span>
                <h1>{title}</h1>
                {#if subtitle}
                    <span class="sub">{subtitle}</span>
                {/if}
            </div>
        </div>

        {#if sortedTracks.length > 0}
            <div class="header-actions">
                <button
                    class="play-all-btn accent-transition"
                    onclick={() => void appStore.playTracks(sortedTracks, 0)}
                >
                    <Play size={13} fill="currentColor" />
                    <span>Play All</span>
                </button>
                <button class="shuffle-btn" title="Shuffle all" onclick={playShuffled}>
                    <Shuffle size={13} />
                    <span>Shuffle</span>
                </button>
            </div>
        {/if}
    </div>

    <div class="table-head">
        <span class="col-num">#</span>
        <button class="col-sort" onclick={() => toggleSort('title')}>
            <span>Title</span>
            {#if sortKey === 'title'}
                {#if sortDir === 'asc'}<ArrowUp size={12} />{:else}<ArrowDown size={12} />{/if}
            {/if}
        </button>
        <button class="col-sort" onclick={() => toggleSort('artist')}>
            <span>Artist</span>
            {#if sortKey === 'artist'}
                {#if sortDir === 'asc'}<ArrowUp size={12} />{:else}<ArrowDown size={12} />{/if}
            {/if}
        </button>
        <button class="col-sort" onclick={() => toggleSort('album')}>
            <span>Album</span>
            {#if sortKey === 'album'}
                {#if sortDir === 'asc'}<ArrowUp size={12} />{:else}<ArrowDown size={12} />{/if}
            {/if}
        </button>
        <button class="col-sort col-right" onclick={() => toggleSort('year')}>
            <span>Year</span>
            {#if sortKey === 'year'}
                {#if sortDir === 'asc'}<ArrowUp size={12} />{:else}<ArrowDown size={12} />{/if}
            {/if}
        </button>
        <button class="col-sort col-right" onclick={() => toggleSort('duration')}>
            <span>Time</span>
            {#if sortKey === 'duration'}
                {#if sortDir === 'asc'}<ArrowUp size={12} />{:else}<ArrowDown size={12} />{/if}
            {/if}
        </button>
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
            <Music size={34} strokeWidth={1.3} />
            <p class="empty-title">No tracks in your library</p>
            <p class="empty-desc">Add a music folder to scan and index your audio collection.</p>
            <button
                class="empty-cta accent-transition"
                onclick={() => appStore.setSection('folders')}
            >
                <FolderPlus size={14} />
                <span>Add Music Folder</span>
            </button>
        </div>
    {:else}
        <div bind:this={scrollEl} class="virtual-scroll">
            <div class="virtual-inner" style="height: {$virtualizer.getTotalSize()}px;">
                {#each $virtualizer.getVirtualItems() as row (row.key)}
                    {@const track = sortedTracks[row.index]}
                    {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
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
                                <PlayingBars
                                    paused={!appStore.playback.isPlaying || appStore.playback.isPaused}
                                />
                            {:else}
                                {row.index + 1}
                            {/if}
                        </span>
                        <div class="col-title">
                            <CoverArt artworkId={track.artworkId} size={isMobile ? 38 : 30} rounded="sm" />
                            <div class="title-stack">
                                <span class="title-text truncate">{track.title || track.fileName}</span>
                                <span class="mobile-artist truncate">{formatTrackArtist(track)}</span>
                            </div>
                        </div>
                        <span class="col-text truncate">{formatTrackArtist(track)}</span>
                        <span class="col-text truncate">{track.albumTitle || 'Unknown Album'}</span>
                        <span class="col-right col-year muted tabular-num">
                            {track.year > 0 ? track.year : '—'}
                        </span>
                        <span class="col-right col-dur muted tabular-num">
                            {formatDuration(track.durationMs)}
                        </span>
                        <div
                            class="col-actions"
                            role="presentation"
                            onclick={(e) => e.stopPropagation()}
                        >
                            <button
                                class="row-icon desktop-action"
                                class:loved={track.love === 1}
                                aria-label={track.love === 1 ? 'Unlove track' : 'Love track'}
                                onclick={() => void appStore.toggleTrackLove(track)}
                            >
                                <Heart
                                    size={13}
                                    fill={track.love === 1 ? 'currentColor' : 'none'}
                                />
                            </button>
                            {#if appStore.customPlaylists.length > 0}
                                <DropdownMenu.Root>
                                    <DropdownMenu.Trigger
                                        class="row-icon desktop-action"
                                        aria-label="Add to playlist"
                                    >
                                        <Plus size={14} />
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
                                class="row-icon mobile-more-btn"
                                aria-label="Track options"
                                onclick={(e) =>
                                    appStore.openTrackContextMenu(e, track, sortedTracks)}
                            >
                                <MoreVertical size={17} />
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
        padding: 14px 20px 0;
        overflow: hidden;
        background: var(--bg-primary);
    }

    .view-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        margin-bottom: 10px;
        gap: 12px;
        flex-shrink: 0;
    }

    .heading-left {
        display: flex;
        align-items: center;
        gap: 10px;
    }

    .title-group {
        display: flex;
        align-items: baseline;
        gap: 8px;
    }

    .count-accent {
        font-size: 14px;
        font-weight: 500;
        color: var(--accent-color);
    }

    .back-btn {
        padding: 5px 10px;
        border-radius: var(--radius-sm);
        background: var(--bg-elevated);
        color: var(--text-secondary);
        font-size: 12px;
    }

    .back-btn:hover {
        color: var(--text-primary);
    }

    h1 {
        font-size: 16px;
        font-weight: 300;
        letter-spacing: -0.005em;
        color: var(--text-secondary);
    }

    .sub {
        font-size: 12px;
        color: var(--text-muted);
    }

    .header-actions {
        display: flex;
        align-items: center;
        gap: 8px;
    }

    .play-all-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 5px 14px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent, #ffffff);
        font-size: 12px;
        font-weight: 600;
    }

    .play-all-btn:hover {
        background: var(--accent-color-hover);
    }

    .shuffle-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 5px 12px;
        border-radius: 999px;
        background: var(--bg-side-pane);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
        font-size: 12px;
    }

    .shuffle-btn:hover {
        color: var(--text-primary);
        border-color: var(--border-strong);
    }

    .table-head,
    .track-row {
        display: grid;
        grid-template-columns: 42px minmax(180px, 2.2fr) minmax(120px, 1.4fr) minmax(120px, 1.4fr) 58px 66px 64px;
        align-items: center;
        gap: 10px;
        padding: 0 10px;
    }

    .table-head {
        height: 32px;
        font-size: 12px;
        font-weight: 600;
        color: var(--text-muted);
        border-bottom: 1px solid var(--border-subtle);
        flex-shrink: 0;
    }

    .col-sort {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        color: inherit;
        text-align: left;
    }

    .col-sort:hover {
        color: var(--text-primary);
    }

    .col-right {
        justify-content: flex-end;
        text-align: right;
    }

    .col-num {
        text-align: right;
        color: var(--text-muted);
        font-size: 11.5px;
    }

    .virtual-scroll {
        flex: 1;
        overflow-y: auto;
        position: relative;
        overflow-anchor: none;
        contain: strict;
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
        border-radius: var(--radius-sm);
        cursor: pointer;
        contain: layout style paint;
        will-change: transform;
    }

    .track-row:hover {
        background: var(--bg-hover);
    }

    .track-row.current {
        background: var(--accent-color-subtle);
    }

    .track-row.current .title-text,
    .track-row.current .col-num {
        color: var(--accent-color);
        font-weight: 600;
    }

    .col-title {
        display: flex;
        align-items: center;
        gap: 10px;
        min-width: 0;
    }

    .title-text {
        font-weight: 500;
        color: var(--text-primary);
    }

    .col-text {
        color: var(--text-secondary);
        font-size: 13px;
    }

    .muted {
        color: var(--text-muted);
        font-size: 12px;
    }

    .col-actions {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: 4px;
    }

    .col-actions :global(.row-icon) {
        width: 26px;
        height: 26px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }

    .col-actions :global(.row-icon:hover) {
        background: var(--bg-active);
        color: var(--text-primary);
    }

    .col-actions :global(.row-icon.loved) {
        color: var(--color-love, #f43f5e);
    }

    .skeleton-list {
        flex: 1;
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding: 12px 4px;
    }

    .empty {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 8px;
        color: var(--text-muted);
        padding: 32px;
        text-align: center;
    }

    .empty-title {
        font-size: 15px;
        font-weight: 600;
        color: var(--text-primary);
    }

    .empty-desc {
        font-size: 12.5px;
        max-width: 340px;
    }

    .empty-cta {
        margin-top: 6px;
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 7px 14px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent, #ffffff);
        font-size: 12.5px;
        font-weight: 600;
    }

    .empty-cta:hover {
        background: var(--accent-color-hover);
    }

    .title-stack {
        display: flex;
        flex-direction: column;
        min-width: 0;
        flex: 1;
    }

    .mobile-artist,
    .col-actions :global(.mobile-more-btn) {
        display: none;
    }

    @media (max-width: 768px) {
        .tracks-view {
            padding: 12px 16px 0;
            overflow-x: clip;
            max-width: 100%;
            min-width: 0;
        }

        .view-header {
            margin-bottom: 8px;
        }

        .play-all-btn,
        .shuffle-btn {
            min-height: 36px;
        }

        .table-head {
            display: none;
        }

        .track-row {
            grid-template-columns: 1fr auto 44px;
            gap: 8px;
            padding: 0 4px 0 8px;
        }

        .col-num,
        .col-text,
        .col-year,
        .col-actions :global(.desktop-action) {
            display: none;
        }

        .mobile-artist {
            display: block;
            font-size: 12px;
            color: var(--text-muted);
        }

        .col-actions :global(.mobile-more-btn) {
            display: grid;
            width: 44px;
            height: 44px;
            border-radius: 50%;
            color: var(--text-muted);
        }
    }
</style>
