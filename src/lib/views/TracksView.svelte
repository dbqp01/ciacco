<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import { ArrowDown, ArrowUp, Heart, Play, Plus } from 'lucide-svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Track } from '../types';

    interface Props {
        tracks?: Track[];
        title?: string;
        subtitle?: string;
        onBack?: () => void;
    }

    let { tracks, title = 'Tracks', subtitle, onBack }: Props = $props();

    type SortKey = 'title' | 'artist' | 'album' | 'year' | 'duration';
    let sortKey = $state<SortKey>('title');
    let sortDir = $state<'asc' | 'desc'>('asc');
    let scrollEl = $state<HTMLDivElement | null>(null);
    let playlistMenuTrackId = $state<number | null>(null);

    let sourceTracks = $derived(tracks ?? appStore.filteredTracks);

    let sortedTracks = $derived.by(() => {
        const list = [...sourceTracks];
        const mul = sortDir === 'asc' ? 1 : -1;
        list.sort((a, b) => {
            switch (sortKey) {
                case 'title':
                    return (a.title || a.fileName).localeCompare(b.title || b.fileName) * mul;
                case 'artist':
                    return formatTrackArtist(a).localeCompare(formatTrackArtist(b)) * mul;
                case 'album':
                    return a.albumTitle.localeCompare(b.albumTitle) * mul;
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
        estimateSize: () => 48,
        overscan: 12,
    });

    $effect(() => {
        $virtualizer.setOptions({
            count: sortedTracks.length,
            getScrollElement: () => scrollEl,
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
</script>

<section class="tracks-view">
    <div class="view-header">
        <div class="heading-left">
            {#if onBack}
                <button class="back-btn" onclick={onBack}>← Back</button>
            {/if}
            <div>
                <h1>{title}</h1>
                <p class="sub">
                    {subtitle ?? `${sortedTracks.length.toLocaleString()} track${sortedTracks.length === 1 ? '' : 's'}`}
                </p>
            </div>
        </div>

        {#if sortedTracks.length > 0}
            <button
                class="play-all-btn accent-transition"
                onclick={() => void appStore.playTracks(sortedTracks, 0)}
            >
                <Play size={14} fill="currentColor" />
                <span>Play All</span>
            </button>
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

    {#if sortedTracks.length === 0}
        <div class="empty">
            No tracks found. Add a music folder in Settings and index your library.
        </div>
    {:else}
        <div bind:this={scrollEl} class="virtual-scroll">
            <div
                class="virtual-inner"
                style="height: {$virtualizer.getTotalSize()}px;"
            >
                {#each $virtualizer.getVirtualItems() as row (row.key)}
                    {@const track = sortedTracks[row.index]}
                    {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
                    <div
                        class="track-row"
                        class:current={isCurrent}
                        style="height: {row.size}px; transform: translateY({row.start}px);"
                        role="button"
                        tabindex="0"
                        onclick={() => void appStore.playTracks(sortedTracks, row.index)}
                        onkeydown={(e) => {
                            if (e.key === 'Enter' || e.key === ' ') {
                                e.preventDefault();
                                void appStore.playTracks(sortedTracks, row.index);
                            }
                        }}
                    >
                        <span class="col-num">{row.index + 1}</span>
                        <div class="col-title">
                            <CoverArt artworkId={track.artworkId} size={32} rounded="sm" />
                            <span class="title-text truncate">{track.title || track.fileName}</span>
                        </div>
                        <span class="col-text truncate">{formatTrackArtist(track)}</span>
                        <span class="col-text truncate">{track.albumTitle || 'Unknown Album'}</span>
                        <span class="col-right muted">{track.year > 0 ? track.year : '—'}</span>
                        <span class="col-right muted">{formatDuration(track.durationMs)}</span>
                        <div
                            class="col-actions"
                            role="presentation"
                            onclick={(e) => e.stopPropagation()}
                        >
                            <button
                                class="row-icon"
                                class:loved={track.love === 1}
                                title={track.love === 1 ? 'Unlove' : 'Love'}
                                aria-label="Toggle love"
                                onclick={() => void appStore.toggleTrackLove(track)}
                            >
                                <Heart
                                    size={14}
                                    fill={track.love === 1 ? 'currentColor' : 'none'}
                                />
                            </button>
                            {#if appStore.customPlaylists.length > 0}
                                <div class="pl-wrap">
                                    <button
                                        class="row-icon"
                                        title="Add to playlist"
                                        aria-label="Add to playlist"
                                        onclick={() => {
                                            playlistMenuTrackId =
                                                playlistMenuTrackId === track.id ? null : track.id;
                                        }}
                                    >
                                        <Plus size={14} />
                                    </button>
                                    {#if playlistMenuTrackId === track.id}
                                        <div class="pl-menu">
                                            {#each appStore.customPlaylists as pl (pl.id)}
                                                <button
                                                    class="pl-menu-item truncate"
                                                    onclick={() => {
                                                        appStore.addTrackToCustomPlaylist(
                                                            pl.id,
                                                            track.id,
                                                        );
                                                        playlistMenuTrackId = null;
                                                    }}
                                                >
                                                    + {pl.name}
                                                </button>
                                            {/each}
                                        </div>
                                    {/if}
                                </div>
                            {/if}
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
        padding: 18px 22px 0;
        overflow: hidden;
    }

    .view-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        margin-bottom: 14px;
        gap: 12px;
        flex-shrink: 0;
    }

    .heading-left {
        display: flex;
        align-items: center;
        gap: 12px;
    }

    .back-btn {
        padding: 6px 10px;
        border-radius: var(--radius-sm);
        background: var(--bg-elevated);
        color: var(--text-secondary);
        font-size: 12.5px;
    }

    .back-btn:hover {
        color: var(--text-primary);
    }

    h1 {
        font-size: 20px;
        font-weight: 700;
        letter-spacing: -0.02em;
    }

    .sub {
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .play-all-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 7px 14px;
        border-radius: 999px;
        background: var(--accent-color);
        color: #ffffff;
        font-size: 12.5px;
        font-weight: 600;
    }

    .play-all-btn:hover {
        background: var(--accent-color-hover);
    }

    .table-head,
    .track-row {
        display: grid;
        grid-template-columns: 44px minmax(180px, 2.2fr) minmax(120px, 1.4fr) minmax(120px, 1.4fr) 62px 64px 66px;
        align-items: center;
        gap: 10px;
        padding: 0 12px;
    }

    .table-head {
        height: 34px;
        font-size: 11.5px;
        font-weight: 600;
        text-transform: uppercase;
        letter-spacing: 0.05em;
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
        font-variant-numeric: tabular-nums;
    }

    .col-num {
        text-align: right;
        color: var(--text-muted);
        font-size: 12px;
        font-variant-numeric: tabular-nums;
    }

    .virtual-scroll {
        flex: 1;
        overflow-y: auto;
        position: relative;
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
    }

    .track-row:hover {
        background: var(--bg-hover);
    }

    .track-row.current {
        background: var(--accent-color-muted);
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
        font-size: 12.5px;
    }

    .col-actions {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: 4px;
    }

    .row-icon {
        width: 26px;
        height: 26px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }

    .row-icon:hover {
        background: var(--bg-active);
        color: var(--text-primary);
    }

    .row-icon.loved {
        color: #f43f5e;
    }

    .pl-wrap {
        position: relative;
    }

    .pl-menu {
        position: absolute;
        right: 0;
        top: 28px;
        min-width: 150px;
        max-width: 200px;
        background: var(--bg-elevated);
        border: 1px solid var(--border-strong);
        border-radius: var(--radius-sm);
        box-shadow: var(--shadow-md);
        padding: 4px;
        z-index: 30;
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .pl-menu-item {
        padding: 6px 8px;
        border-radius: 4px;
        font-size: 12px;
        text-align: left;
        color: var(--text-primary);
    }

    .pl-menu-item:hover {
        background: var(--accent-color-muted);
        color: var(--accent-color);
    }

    .empty {
        flex: 1;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        padding: 32px;
        text-align: center;
    }
</style>
