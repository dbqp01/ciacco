<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import { Play } from 'lucide-svelte';
    import { onMount } from 'svelte';
    import CoverArt from '../components/CoverArt.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Artist, Track } from '../types';
    import TracksView from './TracksView.svelte';

    let scrollEl = $state<HTMLDivElement | null>(null);
    let containerWidth = $state(900);

    let columns = $derived(Math.max(2, Math.floor((containerWidth - 16) / 172)));
    let artists = $derived(appStore.filteredArtists);
    let rowCount = $derived(Math.ceil(artists.length / columns));

    let selectedArtist = $derived<Artist | null>(
        appStore.selectedArtistName
            ? appStore.artists.find((a) => a.name === appStore.selectedArtistName) ?? null
            : null,
    );

    let selectedArtistTracks = $derived<Track[]>(
        selectedArtist
            ? appStore.tracks.filter(
                  (t) =>
                      t.artists.includes(selectedArtist.name) ||
                      t.albumArtists.includes(selectedArtist.name),
              )
            : [],
    );

    const virtualizer = createVirtualizer<HTMLDivElement, HTMLDivElement>({
        count: 0,
        getScrollElement: () => scrollEl,
        estimateSize: () => 228,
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

    function playArtist(artist: Artist) {
        const list = appStore.tracks.filter(
            (t) => t.artists.includes(artist.name) || t.albumArtists.includes(artist.name),
        );
        if (list.length > 0) void appStore.playTracks(list, 0);
    }
</script>

{#if selectedArtist}
    <TracksView
        tracks={selectedArtistTracks}
        title={selectedArtist.name}
        subtitle={`${selectedArtist.albumCount} album${selectedArtist.albumCount === 1 ? '' : 's'} · ${selectedArtistTracks.length} track${selectedArtistTracks.length === 1 ? '' : 's'}`}
        onBack={() => {
            appStore.selectedArtistName = null;
        }}
    />
{:else}
    <section class="artists-view">
        <div class="view-header">
            <h1>Artists</h1>
            <p class="sub">{artists.length.toLocaleString()} artist{artists.length === 1 ? '' : 's'}</p>
        </div>

        {#if artists.length === 0}
            <div class="empty">No artists found in your library.</div>
        {:else}
            <div bind:this={scrollEl} class="virtual-scroll">
                <div class="virtual-inner" style="height: {$virtualizer.getTotalSize()}px;">
                    {#each $virtualizer.getVirtualItems() as vRow (vRow.key)}
                        {@const startIdx = vRow.index * columns}
                        {@const rowItems = artists.slice(startIdx, startIdx + columns)}
                        <div
                            class="artist-row"
                            style="grid-template-columns: repeat({columns}, minmax(0, 1fr)); transform: translateY({vRow.start}px);"
                        >
                            {#each rowItems as artist (artist.name)}
                                <div
                                    class="artist-card"
                                    role="button"
                                    tabindex="0"
                                    onclick={() => {
                                        appStore.selectedArtistName = artist.name;
                                    }}
                                    ondblclick={() => playArtist(artist)}
                                    onkeydown={(e) => {
                                        if (e.key === 'Enter') {
                                            appStore.selectedArtistName = artist.name;
                                        }
                                    }}
                                >
                                    <div class="avatar-wrap">
                                        <CoverArt
                                            artworkId={artist.artworkId}
                                            alt={artist.name}
                                            rounded="full"
                                            className="artist-cover"
                                        />
                                        <button
                                            class="hover-play accent-transition"
                                            title="Play artist"
                                            aria-label={`Play ${artist.name}`}
                                            onclick={(e) => {
                                                e.stopPropagation();
                                                playArtist(artist);
                                            }}
                                        >
                                            <Play size={16} fill="currentColor" class="play-shift" />
                                        </button>
                                    </div>
                                    <div class="artist-name truncate" title={artist.name}>
                                        {artist.name}
                                    </div>
                                    <div class="artist-sub truncate">
                                        {artist.albumCount} albums · {artist.trackCount} tracks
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
    .artists-view {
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

    .artist-row {
        position: absolute;
        top: 0;
        left: 0;
        width: 100%;
        display: grid;
        gap: 16px;
        padding-bottom: 16px;
    }

    .artist-card {
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-md);
        padding: 14px 12px 12px;
        text-align: center;
        cursor: pointer;
        transition:
            background-color 160ms ease,
            border-color 160ms ease,
            transform 160ms ease;
    }

    .artist-card:hover {
        background: var(--bg-hover);
        border-color: var(--border-strong);
        transform: translateY(-2px);
    }

    .avatar-wrap {
        position: relative;
        width: 112px;
        margin: 0 auto 10px;
    }

    .avatar-wrap :global(.artist-cover) {
        width: 112px;
        height: 112px;
    }

    .hover-play {
        position: absolute;
        right: 2px;
        bottom: 2px;
        width: 34px;
        height: 34px;
        border-radius: 50%;
        background: var(--accent-color);
        color: #ffffff;
        display: grid;
        place-items: center;
        box-shadow: var(--shadow-md);
        opacity: 0;
        transform: translateY(4px);
    }

    .artist-card:hover .hover-play {
        opacity: 1;
        transform: translateY(0);
    }

    .hover-play :global(.play-shift) {
        margin-left: 2px;
    }

    .artist-name {
        font-size: 13.5px;
        font-weight: 600;
    }

    .artist-sub {
        font-size: 11.5px;
        color: var(--text-muted);
        margin-top: 2px;
    }

    .empty {
        flex: 1;
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }
</style>
