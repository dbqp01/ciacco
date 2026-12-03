<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import { Play } from 'lucide-svelte';
    import { onMount } from 'svelte';
    import { formatAlbumArtist, formatDuration } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Album, Track } from '../types';
    import TracksView from './TracksView.svelte';

    let scrollEl = $state<HTMLDivElement | null>(null);
    let containerWidth = $state(900);

    let columns = $derived(Math.max(2, Math.floor((containerWidth - 16) / 186)));
    let albums = $derived(appStore.filteredAlbums);
    let rowCount = $derived(Math.ceil(albums.length / columns));

    let selectedAlbum = $derived<Album | null>(
        appStore.selectedAlbumKey
            ? appStore.albums.find((a) => a.albumKey === appStore.selectedAlbumKey) ?? null
            : null,
    );

    let selectedAlbumTracks = $derived<Track[]>(
        selectedAlbum
            ? appStore.tracks
                  .filter((t) => t.albumKey === selectedAlbum.albumKey)
                  .sort((a, b) => a.discNumber - b.discNumber || a.trackNumber - b.trackNumber)
            : [],
    );

    const virtualizer = createVirtualizer<HTMLDivElement, HTMLDivElement>({
        count: 0,
        getScrollElement: () => scrollEl,
        estimateSize: () => 244,
        overscan: 4,
    });

    $effect(() => {
        $virtualizer.setOptions({
            count: rowCount,
            getScrollElement: () => scrollEl,
        });
    });

    onMount(() => {
        if (!scrollEl || typeof ResizeObserver === 'undefined') return;
        const ro = new ResizeObserver((entries) => {
            for (const entry of entries) {
                containerWidth = entry.contentRect.width;
            }
        });
        ro.observe(scrollEl);
        return () => ro.disconnect();
    });

    function getAlbumTracks(albumKey: string): Track[] {
        return appStore.tracks
            .filter((t) => t.albumKey === albumKey)
            .sort((a, b) => a.discNumber - b.discNumber || a.trackNumber - b.trackNumber);
    }

    function playAlbum(album: Album) {
        const list = getAlbumTracks(album.albumKey);
        if (list.length > 0) {
            void appStore.playTracks(list, 0);
        }
    }
</script>

{#if selectedAlbum}
    <TracksView
        tracks={selectedAlbumTracks}
        title={selectedAlbum.title || 'Unknown Album'}
        subtitle={`${formatAlbumArtist(selectedAlbum)} · ${selectedAlbum.year > 0 ? `${selectedAlbum.year} · ` : ''}${selectedAlbumTracks.length} tracks · ${formatDuration(selectedAlbum.durationMs)}`}
        onBack={() => {
            appStore.selectedAlbumKey = null;
        }}
    />
{:else}
    <section class="albums-view">
        <div class="view-header">
            <div>
                <h1>Albums</h1>
                <p class="sub">{albums.length.toLocaleString()} album{albums.length === 1 ? '' : 's'}</p>
            </div>
        </div>

        {#if albums.length === 0}
            <div class="empty">
                No albums yet. Add your music folders in Settings to build your collection.
            </div>
        {:else}
            <div bind:this={scrollEl} class="virtual-scroll">
                <div class="virtual-inner" style="height: {$virtualizer.getTotalSize()}px;">
                    {#each $virtualizer.getVirtualItems() as vRow (vRow.key)}
                        {@const startIdx = vRow.index * columns}
                        {@const rowItems = albums.slice(startIdx, startIdx + columns)}
                        <div
                            class="album-row"
                            style="grid-template-columns: repeat({columns}, minmax(0, 1fr)); transform: translateY({vRow.start}px);"
                        >
                            {#each rowItems as album (album.albumKey)}
                                <div
                                    class="album-card"
                                    role="button"
                                    tabindex="0"
                                    onclick={() => {
                                        appStore.selectedAlbumKey = album.albumKey;
                                    }}
                                    ondblclick={() => playAlbum(album)}
                                    onkeydown={(e) => {
                                        if (e.key === 'Enter') {
                                            appStore.selectedAlbumKey = album.albumKey;
                                        }
                                    }}
                                >
                                    <div class="art-wrap">
                                        <CoverArt
                                            artworkId={album.artworkId}
                                            alt={album.title}
                                            rounded="md"
                                            className="album-cover"
                                        />
                                        <button
                                            class="hover-play accent-transition"
                                            title="Play album"
                                            aria-label={`Play ${album.title}`}
                                            onclick={(e) => {
                                                e.stopPropagation();
                                                playAlbum(album);
                                            }}
                                        >
                                            <Play size={17} fill="currentColor" class="play-shift" />
                                        </button>
                                    </div>
                                    <div class="album-title truncate" title={album.title}>
                                        {album.title || 'Unknown Album'}
                                    </div>
                                    <div class="album-artist truncate">
                                        {formatAlbumArtist(album)}
                                    </div>
                                </div>
                            {/each}
                        </div>
                    {/each}
                </div>
            </div>
        {/if}
    </section>
{/if}

<style>
    .albums-view {
        display: flex;
        flex-direction: column;
        height: 100%;
        padding: 18px 22px 0;
        overflow: hidden;
    }

    .view-header {
        margin-bottom: 14px;
        flex-shrink: 0;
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

    .virtual-scroll {
        flex: 1;
        overflow-y: auto;
        position: relative;
        padding-right: 4px;
    }

    .virtual-inner {
        position: relative;
        width: 100%;
    }

    .album-row {
        position: absolute;
        top: 0;
        left: 0;
        width: 100%;
        display: grid;
        gap: 16px;
        padding-bottom: 16px;
    }

    .album-card {
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-md);
        padding: 10px;
        cursor: pointer;
        transition:
            background-color 160ms ease,
            border-color 160ms ease,
            transform 160ms ease;
    }

    .album-card:hover {
        background: var(--bg-hover);
        border-color: var(--border-strong);
        transform: translateY(-2px);
    }

    .art-wrap {
        position: relative;
        width: 100%;
        margin-bottom: 8px;
    }

    .art-wrap :global(.album-cover) {
        width: 100%;
    }

    .hover-play {
        position: absolute;
        right: 8px;
        bottom: 8px;
        width: 38px;
        height: 38px;
        border-radius: 50%;
        background: var(--accent-color);
        color: #ffffff;
        display: grid;
        place-items: center;
        box-shadow: var(--shadow-md);
        opacity: 0;
        transform: translateY(4px);
        transition:
            opacity 160ms ease,
            transform 160ms ease,
            background-color 200ms ease;
    }

    .album-card:hover .hover-play {
        opacity: 1;
        transform: translateY(0);
    }

    .hover-play:hover {
        background: var(--accent-color-hover);
        transform: scale(1.06);
    }

    .hover-play :global(.play-shift) {
        margin-left: 2px;
    }

    .album-title {
        font-size: 13.5px;
        font-weight: 600;
        color: var(--text-primary);
    }

    .album-artist {
        font-size: 12px;
        color: var(--text-secondary);
        margin-top: 2px;
    }

    .empty {
        flex: 1;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        text-align: center;
    }
</style>
