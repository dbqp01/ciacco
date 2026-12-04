<script lang="ts">
    import { Select } from 'bits-ui';
    import {
        ArrowLeft,
        Check,
        ChevronDown,
        Disc3,
        Heart,
        MoreVertical,
        Play,
        Shuffle,
    } from 'lucide-svelte';
    import { formatAlbumArtist, formatDuration, formatTrackArtist } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import EmptyState from '../components/EmptyState.svelte';
    import PlayingBars from '../components/PlayingBars.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Album, Track } from '../types';

    const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

    type AlbumSort = 'title' | 'artist' | 'year' | 'dateAdded';
    let sortBy = $state<AlbumSort>('title');
    let mobileDetailOpen = $state(Boolean(appStore.selectedAlbumKey));

    const sortItems: { value: AlbumSort; label: string }[] = [
        { value: 'title', label: 'Por título' },
        { value: 'artist', label: 'Por artista' },
        { value: 'year', label: 'Por año' },
        { value: 'dateAdded', label: 'Agregado recientemente' },
    ];

    let sortLabel = $derived(sortItems.find((i) => i.value === sortBy)?.label ?? 'Por título');

    let albums = $derived.by<Album[]>(() => {
        const list = [...appStore.filteredAlbums];
        list.sort((a, b) => {
            switch (sortBy) {
                case 'title':
                    return collator.compare(a.title, b.title);
                case 'artist':
                    return collator.compare(formatAlbumArtist(a), formatAlbumArtist(b));
                case 'year':
                    return (b.year || 0) - (a.year || 0) || collator.compare(a.title, b.title);
                case 'dateAdded':
                    return (b.dateAdded || 0) - (a.dateAdded || 0);
            }
        });
        return list;
    });

    let selectedAlbum = $derived<Album | null>(
        appStore.selectedAlbumKey
            ? albums.find((a) => a.albumKey === appStore.selectedAlbumKey) ?? albums[0] ?? null
            : albums[0] ?? null,
    );

    // O(1) lookup via pre-sorted Map in appStore
    let albumTracks = $derived<Track[]>(
        selectedAlbum ? appStore.tracksByAlbumKey.get(selectedAlbum.albumKey) ?? [] : [],
    );

    function playAlbum(album: Album, shuffle = false) {
        const list = appStore.tracksByAlbumKey.get(album.albumKey) ?? [];
        if (list.length === 0) return;
        if (shuffle && !appStore.playback.isShuffled) appStore.toggleShuffle();
        const start = shuffle ? Math.floor(Math.random() * list.length) : 0;
        void appStore.playTracks(list, start);
    }
</script>

<section class="albums-split" class:mobile-detail={mobileDetailOpen && Boolean(selectedAlbum)}>
    <!-- Left pane: Album cover grid -->
    <div class="grid-pane">
        <div class="pane-head">
            <div class="head-left">
                <h1 class="pane-title">Álbumes</h1>
                <span class="pane-count tabular-num">{albums.length}</span>
            </div>

            <Select.Root
                type="single"
                value={sortBy}
                items={sortItems}
                onValueChange={(v) => {
                    sortBy = v as AlbumSort;
                }}
            >
                <Select.Trigger class="dopamine-select-trigger" aria-label="Ordenar álbumes">
                    <span>{sortLabel}</span>
                    <ChevronDown size={13} />
                </Select.Trigger>
                <Select.Portal>
                    <Select.Content class="dopamine-menu-content" sideOffset={4} align="end">
                        {#each sortItems as item (item.value)}
                            <Select.Item
                                value={item.value}
                                label={item.label}
                                class="dopamine-menu-item"
                            >
                                {#snippet children({ selected })}
                                    <span>{item.label}</span>
                                    {#if selected}
                                        <Check size={13} />
                                    {/if}
                                {/snippet}
                            </Select.Item>
                        {/each}
                    </Select.Content>
                </Select.Portal>
            </Select.Root>
        </div>

        {#if appStore.isLoadingLibrary}
            <div class="skeleton-grid">
                {#each Array(12) as _, idx (idx)}
                    <div class="skeleton-card"></div>
                {/each}
            </div>
        {:else if albums.length === 0}
            <div class="empty-state">
                <EmptyState
                    title="Todavía no hay álbumes"
                    description="Agrega una carpeta de música para explorar tus álbumes."
                    onaction={() => appStore.setSection('folders')}
                >
                    {#snippet icon()}
                        <Disc3 size={34} strokeWidth={1.3} />
                    {/snippet}
                </EmptyState>
            </div>
        {:else}
            <div class="grid-scroll">
                <div class="album-grid">
                    {#each albums as album (album.albumKey)}
                        {@const isSelected = selectedAlbum?.albumKey === album.albumKey}
                        <div
                            class="album-card"
                            class:selected={isSelected}
                            role="button"
                            tabindex="0"
                            onclick={() => {
                                appStore.selectedAlbumKey = album.albumKey;
                                mobileDetailOpen = true;
                            }}
                            ondblclick={() => playAlbum(album)}
                            onkeydown={(e) => {
                                if (e.key === 'Enter') {
                                    appStore.selectedAlbumKey = album.albumKey;
                                    mobileDetailOpen = true;
                                }
                            }}
                        >
                            <div class="cover-wrap">
                                <CoverArt
                                    artworkId={album.artworkId}
                                    alt={album.title}
                                    rounded="sm"
                                />
                                <button
                                    class="hover-play accent-transition"
                                    aria-label={`Reproducir ${album.title}`}
                                    onclick={(e) => {
                                        e.stopPropagation();
                                        playAlbum(album);
                                    }}
                                >
                                    <Play size={15} fill="currentColor" />
                                </button>
                            </div>
                            <div class="album-title truncate" title={album.title}>
                                {album.title || 'Álbum desconocido'}
                            </div>
                            <div class="album-artist truncate">{formatAlbumArtist(album)}</div>
                        </div>
                    {/each}
                </div>
            </div>
        {/if}
    </div>

    <!-- Right pane: Selected album tracklist -->
    <aside class="detail-pane">
        {#if selectedAlbum}
            <div class="mobile-back-bar">
                <button
                    class="mobile-back-btn"
                    onclick={() => {
                        mobileDetailOpen = false;
                    }}
                >
                    <ArrowLeft size={18} />
                    <span>Álbumes</span>
                </button>
            </div>
            <div class="album-hero">
                <CoverArt
                    artworkId={selectedAlbum.artworkId}
                    alt={selectedAlbum.title}
                    size={96}
                    rounded="sm"
                />
                <div class="hero-meta">
                    <h2 class="truncate" title={selectedAlbum.title}>
                        {selectedAlbum.title || 'Álbum desconocido'}
                    </h2>
                    <div class="hero-artist truncate">{formatAlbumArtist(selectedAlbum)}</div>
                    <div class="hero-sub">
                        {#if selectedAlbum.year > 0}
                            <span class="tabular-num">{selectedAlbum.year}</span>
                        {/if}
                        <span class="tabular-num">
                            {albumTracks.length} {albumTracks.length === 1 ? 'canción' : 'canciones'}
                        </span>
                        {#if selectedAlbum.durationMs > 0}
                            <span class="tabular-num">{formatDuration(selectedAlbum.durationMs)}</span>
                        {/if}
                    </div>
                    <div class="hero-actions">
                        <button
                            class="play-btn accent-transition"
                            onclick={() => playAlbum(selectedAlbum, false)}
                        >
                            <Play size={13} fill="currentColor" />
                            <span>Reproducir</span>
                        </button>
                        <button
                            class="shuffle-btn"
                            onclick={() => playAlbum(selectedAlbum, true)}
                        >
                            <Shuffle size={13} />
                            <span>Aleatorio</span>
                        </button>
                    </div>
                </div>
            </div>

            <div class="detail-tracks">
                {#each albumTracks as track, i (`${track.id}-${i}`)}
                    {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
                    <div
                        class="track-row"
                        class:current={isCurrent}
                        role="button"
                        tabindex="0"
                        onclick={() => void appStore.playTracks(albumTracks, i)}
                        oncontextmenu={(e) =>
                            appStore.openTrackContextMenu(e, track, albumTracks)}
                        onkeydown={(e) => {
                            if (e.target !== e.currentTarget) return;
                            if (e.key === 'Enter') void appStore.playTracks(albumTracks, i);
                        }}
                    >
                        <span class="t-num tabular-num">
                            {#if isCurrent}
                                <PlayingBars
                                    paused={!appStore.playback.isPlaying || appStore.playback.isPaused}
                                />
                            {:else}
                                {track.trackNumber > 0 ? track.trackNumber : i + 1}
                            {/if}
                        </span>
                        <div class="t-info">
                            <div class="t-title truncate">{track.title || track.fileName}</div>
                            {#if formatTrackArtist(track) !== formatAlbumArtist(selectedAlbum)}
                                <div class="t-artist truncate">{formatTrackArtist(track)}</div>
                            {/if}
                        </div>
                        <button
                            class="love-btn"
                            class:loved={track.love === 1}
                            aria-label={track.love === 1 ? 'Quitar de Me gusta' : 'Agregar a Me gusta'}
                            onclick={(e) => {
                                e.stopPropagation();
                                void appStore.toggleTrackLove(track);
                            }}
                        >
                            <Heart size={13} fill={track.love === 1 ? 'currentColor' : 'none'} />
                        </button>
                        <span class="t-dur tabular-num">{formatDuration(track.durationMs)}</span>
                        <button
                            class="mobile-more-btn"
                            aria-label="Opciones de la canción"
                            onclick={(e) => appStore.openTrackContextMenu(e, track, albumTracks)}
                        >
                            <MoreVertical size={16} />
                        </button>
                    </div>
                {/each}
            </div>
        {:else}
            <div class="empty-state">Elige un álbum para ver sus canciones.</div>
        {/if}
    </aside>
</section>

<style>
    .albums-split {
        display: grid;
        grid-template-columns: minmax(360px, 1.5fr) minmax(320px, 1fr);
        height: 100%;
        width: 100%;
        overflow: hidden;
    }

    .grid-pane {
        display: flex;
        flex-direction: column;
        height: 100%;
        min-width: 0;
        overflow: hidden;
        background: transparent;
    }

    .pane-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 14px 20px 10px;
        flex-shrink: 0;
    }

    .head-left {
        display: flex;
        align-items: baseline;
        gap: 8px;
    }

    .pane-count {
        font-size: 12px;
        font-weight: 500;
        color: var(--text-muted);
    }

    .pane-title {
        font-size: 19px;
        font-weight: 600;
        letter-spacing: -0.018em;
        color: var(--text-primary);
    }

    .grid-scroll {
        flex: 1;
        overflow-y: auto;
        padding: 4px 20px 22px;
    }

    .album-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(144px, 1fr));
        gap: 18px 16px;
    }

    .album-card {
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 6px;
        border-radius: var(--radius-md);
        border: 1px solid transparent;
        cursor: pointer;
        content-visibility: auto;
        contain-intrinsic-size: auto 192px;
        transition:
            transform 180ms var(--ease-out-quart),
            background-color 150ms var(--ease-out-quart),
            border-color 150ms var(--ease-out-quart);
    }

    .album-card:hover {
        background: var(--bg-hover);
        transform: translateY(-3px);
    }

    .album-card.selected {
        background: var(--accent-soft);
        border-color: var(--accent-ring);
    }

    .cover-wrap {
        position: relative;
        width: 100%;
    }

    .hover-play {
        position: absolute;
        right: 8px;
        bottom: 8px;
        width: 34px;
        height: 34px;
        border-radius: 50%;
        background: var(--accent-color);
        color: var(--color-on-accent);
        display: grid;
        place-items: center;
        box-shadow: var(--shadow-sm);
        transition: transform 160ms var(--ease-out-quart);
    }

    .hover-play:hover {
        background: var(--accent-color-hover);
        transform: scale(1.06);
    }

    .album-title {
        font-size: 13px;
        font-weight: 500;
        color: var(--text-primary);
        line-height: 1.3;
    }

    .album-artist {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .detail-pane {
        display: flex;
        flex-direction: column;
        height: 100%;
        min-width: 0;
        overflow: hidden;
        background: var(--bg-side-pane);
    }

    .album-hero {
        display: flex;
        align-items: center;
        gap: 16px;
        padding: 20px 18px 16px;
        flex-shrink: 0;
    }

    .hero-meta {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        gap: 3px;
    }

    h2 {
        font-size: 19px;
        font-weight: 300;
        letter-spacing: -0.015em;
        overflow-wrap: break-word;
        min-width: 0;
    }

    .hero-artist {
        font-size: 13px;
        color: var(--text-secondary);
    }

    .hero-sub {
        display: flex;
        align-items: center;
        gap: 10px;
        font-size: 11.5px;
        color: var(--text-muted);
        margin-top: 2px;
    }

    .hero-actions {
        display: flex;
        align-items: center;
        gap: 8px;
        margin-top: 8px;
    }

    .play-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 5px 14px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12px;
        font-weight: 600;
    }

    .play-btn:hover {
        background: var(--accent-color-hover);
    }

    .shuffle-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 5px 12px;
        border-radius: 999px;
        background: var(--bg-elevated);
        color: var(--text-secondary);
        font-size: 12px;
        font-weight: 500;
    }

    .shuffle-btn:hover {
        color: var(--text-primary);
        background: var(--bg-active);
    }

    .detail-tracks {
        flex: 1;
        overflow-y: auto;
        padding: 8px 10px 16px;
    }

    .track-row {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 7px 8px;
        border-radius: var(--radius-sm);
        cursor: pointer;
    }

    .track-row:hover {
        background: var(--bg-hover);
    }

    .track-row.current {
        background: var(--accent-color-subtle);
    }

    .track-row.current .t-title,
    .track-row.current .t-num {
        color: var(--accent-text);
        font-weight: 600;
    }

    .t-num {
        width: 24px;
        text-align: right;
        font-size: 11.5px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .t-info {
        flex: 1;
        min-width: 0;
    }

    .t-title {
        font-size: 13px;
        font-weight: 500;
    }

    .t-artist {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .love-btn {
        width: 24px;
        height: 24px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0;
        flex-shrink: 0;
    }

    .track-row:hover .love-btn,
    .track-row:focus-within .love-btn,
    .love-btn.loved {
        opacity: 1;
    }

    .love-btn.loved {
        color: var(--color-love);
    }

    .t-dur {
        font-size: 11.5px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .skeleton-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(144px, 1fr));
        gap: 18px 16px;
        padding: 4px 20px 22px;
    }

    .skeleton-card {
        aspect-ratio: 1 / 1;
        border-radius: var(--radius-sm);
        background: var(--bg-hover);
    }

    .empty-state {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 8px;
        padding: 32px;
        text-align: center;
        color: var(--text-muted);
        font-size: 13px;
    }

    .mobile-back-bar,
    .mobile-more-btn {
        display: none;
    }

    @media (max-width: 768px) {
        .albums-split {
            display: flex;
            flex-direction: column;
            overflow-x: clip;
            max-width: 100%;
            min-width: 0;
        }

        .albums-split:not(.mobile-detail) .detail-pane {
            display: none;
        }

        .albums-split.mobile-detail .grid-pane {
            display: none;
        }

        .pane-head {
            padding: 12px 16px 8px;
        }

        .grid-scroll {
            padding: 4px 16px 24px;
            overflow-x: clip;
        }

        .album-grid {
            grid-template-columns: repeat(2, minmax(0, 1fr));
            gap: 12px 10px;
        }

        .skeleton-grid {
            grid-template-columns: repeat(2, minmax(0, 1fr));
            gap: 12px 10px;
            padding: 4px 16px 24px;
        }

        .mobile-back-bar {
            display: flex;
            align-items: center;
            padding: 6px 8px;
            border-bottom: 1px solid var(--border-subtle);
            flex-shrink: 0;
        }

        .mobile-back-btn {
            display: inline-flex;
            align-items: center;
            gap: 6px;
            min-height: 44px;
            padding: 0 10px;
            border-radius: var(--radius-md);
            font-size: 14px;
            font-weight: 500;
            color: var(--accent-text);
        }

        .album-hero {
            padding: 14px 14px 12px;
        }

        .play-btn,
        .shuffle-btn {
            min-height: 36px;
        }

        .detail-tracks {
            padding: 4px 8px 20px;
        }

        .track-row {
            min-height: 52px;
            padding: 6px 4px 6px 8px;
        }

        .love-btn {
            display: none;
        }

        .mobile-more-btn {
            display: grid;
            place-items: center;
            width: 44px;
            height: 44px;
            border-radius: 50%;
            color: var(--text-muted);
            flex-shrink: 0;
        }
    }
</style>
