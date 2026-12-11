<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import { Select } from 'bits-ui';
    import { onDestroy, tick, untrack } from 'svelte';
    import {
        ArrowLeft,
        Check,
        ChevronDown,
        Disc3,
        Play,
        Search,
        Shuffle,
    } from 'lucide-svelte';
    import { formatAlbumArtist, formatDuration, formatTrackArtist } from '../api';
    import AlbumCard from '../components/AlbumCard.svelte';
    import CoverArt from '../components/CoverArt.svelte';
    import EmptyState from '../components/EmptyState.svelte';
    import TrackRow from '../components/TrackRow.svelte';
    import { calibrateAccentTokens } from '../color';
    import { mobileViewport } from '../mobile.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Album, Track } from '../types';

    const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

    type AlbumSort = 'title' | 'artist' | 'year' | 'dateAdded';
    let sortBy = $state<AlbumSort>('title');
    let mobileDetailOpen = $state(Boolean(appStore.selectedAlbumKey));
    let isMobile = $derived(mobileViewport.current);

    const sortItems: { value: AlbumSort; label: string }[] = [
        { value: 'title', label: 'Por título' },
        { value: 'artist', label: 'Por artista' },
        { value: 'year', label: 'Por año' },
        { value: 'dateAdded', label: 'Agregado recientemente' },
    ];

    let sortLabel = $derived(sortItems.find((i) => i.value === sortBy)?.label ?? 'Por título');

    let albums = $derived.by<Album[]>(() => {
        const list = [...appStore.filteredAlbums];
        // Format once per album instead of twice per comparison.
        const artistText =
            sortBy === 'artist'
                ? new Map(list.map((a): [Album, string] => [a, formatAlbumArtist(a)]))
                : null;
        list.sort((a, b) => {
            switch (sortBy) {
                case 'title':
                    return collator.compare(a.title, b.title);
                case 'artist':
                    return collator.compare(artistText!.get(a)!, artistText!.get(b)!);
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

    // The album being browsed sets the view's palette; playback chrome keeps the
    // playing cover's. Only an explicit selection (or an open mobile sheet) wins,
    // and an unresolved accent falls back to the global theme vars.
    let themedAlbum = $derived(
        selectedAlbum && appStore.selectedAlbumKey && !(isMobile && !mobileDetailOpen)
            ? selectedAlbum
            : null,
    );
    let viewAccent = $derived.by(() => {
        void appStore.accentRevision;
        if (!appStore.settings.followAlbumCoverColor) return null;
        return appStore.peekAccent(themedAlbum?.artworkId ?? null);
    });
    $effect(() => {
        const id = themedAlbum?.artworkId;
        if (id && appStore.settings.followAlbumCoverColor) void appStore.ensureAccent(id);
        // The shell wash takes the browsed album's hue; the GPU bloom stays the music's.
        appStore.ambientAccentOverride = viewAccent;
        return () => {
            appStore.ambientAccentOverride = null;
        };
    });
    let themeStyle = $derived.by(() => {
        const hex = viewAccent;
        if (!hex) return '';
        const mode = appStore.effectiveTheme;
        const t = calibrateAccentTokens(hex, mode, { isDynamicCover: true });
        return `--accent-color:${t.accent};--accent-color-hover:${t.accentHover};--accent-soft:${t.accentSoft};--accent-color-subtle:${t.accentSoft};--accent-color-muted:${t.accentMuted};--accent-ring:${t.accentRing};--color-on-accent:${t.onAccent};--accent-text:${t.accentText};--accent-gradient-end:${t.gradientEnd};`;
    });

    // Reordering motion: cards that survive the sort fly from their old spot,
    // newcomers settle in. One-shot, compositor-only, off under reduced motion.
    function changeSort(v: AlbumSort) {
        if (v === sortBy) return;
        const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
        const before = new Map<string, DOMRect>();
        if (!reduce && gridScroller) {
            for (const el of gridScroller.querySelectorAll<HTMLElement>(
                '.album-card[data-album-key]',
            )) {
                before.set(el.dataset.albumKey ?? '', el.getBoundingClientRect());
            }
        }
        sortBy = v;
        // Reordering the virtual rows resets the offset by hand.
        if (gridScroller) gridScroller.scrollTop = 0;
        if (reduce) return;
        void tick().then(() => {
            const cards =
                gridScroller?.querySelectorAll<HTMLElement>('.album-card[data-album-key]') ?? [];
            for (const el of cards) {
                const prev = before.get(el.dataset.albumKey ?? '');
                if (prev) {
                    const now = el.getBoundingClientRect();
                    const dx = prev.left - now.left;
                    const dy = prev.top - now.top;
                    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
                    el.animate(
                        [{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }],
                        { duration: 260, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
                    );
                } else {
                    el.animate(
                        [
                            { opacity: 0, transform: 'translate3d(0, 6px, 0)' },
                            { opacity: 1, transform: 'none' },
                        ],
                        { duration: 200, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
                    );
                }
            }
        });
    }

    // Row-based grid virtualization: one virtual item per row of covers, sized from the pane width.
    const ALBUM_MIN = 156;
    const CARD_EXTRA = 52; // cover→title gap, title, subtitle and card padding
    let gridScroller = $state<HTMLDivElement | null>(null);
    let gridWidth = $state(0);
    let colGap = $derived(isMobile ? 12 : 20);
    let rowGap = $derived(isMobile ? 16 : 24);
    let columns = $derived.by(() => {
        if (isMobile) return 2;
        if (gridWidth <= 0) return 4;
        return Math.max(1, Math.floor((gridWidth + colGap) / (ALBUM_MIN + colGap)));
    });
    let columnWidth = $derived(
        gridWidth > 0 ? (gridWidth - (columns - 1) * colGap) / columns : ALBUM_MIN,
    );
    let rowHeight = $derived(columnWidth + (isMobile ? 48 : CARD_EXTRA) + rowGap);
    let rowCount = $derived(Math.ceil(albums.length / columns));

    const gridVirtualizer = createVirtualizer<HTMLDivElement, HTMLDivElement>({
        count: 0,
        getScrollElement: () => gridScroller,
        estimateSize: () => rowHeight,
        overscan: 4,
    });

    $effect(() => {
        const count = rowCount;
        const el = gridScroller;
        const rh = rowHeight;
        untrack(() => {
            $gridVirtualizer.setOptions({
                count,
                // count 0 unmounts the scroller, so disable to clear the retained scroll offset.
                enabled: count > 0,
                getScrollElement: () => el,
                estimateSize: () => rh,
            });
            $gridVirtualizer.measure();
        });
    });

    // Android back: close the mobile album detail before leaving the section.
    const viewBack = (): boolean => {
        if (!mobileDetailOpen || !selectedAlbum || !isMobile) return false;
        mobileDetailOpen = false;
        return true;
    };
    appStore.registerViewBack(viewBack);
    onDestroy(() => appStore.clearViewBack(viewBack));
</script>

<section
    class="albums-split"
    class:mobile-detail={mobileDetailOpen && Boolean(selectedAlbum)}
    style={themeStyle}
>
    <!-- Left pane: Album cover grid -->
    <div class="grid-pane">
        <div class="pane-head">
            <div class="head-left">
                <h1 class="pane-title">Álbumes</h1>
                <span class="pane-count tabular-num">{albums.length}</span>
            </div>

            <div class="head-right">
                <Select.Root
                    type="single"
                    value={sortBy}
                    items={sortItems}
                    onValueChange={(v) => changeSort(v as AlbumSort)}
                >
                    <Select.Trigger class="ciacco-select-trigger" aria-label="Ordenar álbumes">
                        <span>{sortLabel}</span>
                        <ChevronDown size={13} />
                    </Select.Trigger>
                    <Select.Portal>
                        <Select.Content class="ciacco-menu-content" sideOffset={4} align="end">
                            {#each sortItems as item (item.value)}
                                <Select.Item
                                    value={item.value}
                                    label={item.label}
                                    class="ciacco-menu-item"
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
                <button
                    class="mobile-search-trigger"
                    aria-label="Buscar en la biblioteca"
                    onclick={() => (appStore.searchOpen = true)}
                >
                    <Search size={20} />
                </button>
            </div>
        </div>

        {#if appStore.libraryBusy && albums.length === 0}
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
            <div bind:this={gridScroller} class="grid-scroll">
                <div
                    class="virtual-inner"
                    bind:clientWidth={gridWidth}
                    style="height: {$gridVirtualizer.getTotalSize()}px;"
                >
                    {#each $gridVirtualizer.getVirtualItems().filter((r) => r.index < rowCount) as vrow (vrow.key)}
                        {@const rowAlbums = albums.slice(
                            vrow.index * columns,
                            vrow.index * columns + columns,
                        )}
                        <div
                            class="album-row"
                            style="height: {vrow.size}px; transform: translate3d(0, {vrow.start}px, 0); grid-template-columns: repeat({columns}, minmax(0, 1fr)); column-gap: {colGap}px;"
                        >
                            {#each rowAlbums as album (album.albumKey)}
                                <AlbumCard
                                    {album}
                                    selected={!isMobile && selectedAlbum?.albumKey === album.albumKey}
                                    onopen={() => {
                                        appStore.selectedAlbumKey = album.albumKey;
                                        mobileDetailOpen = true;
                                    }}
                                />
                            {/each}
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
            {#key selectedAlbum.albumKey}
            <div class="album-hero">
                <div class="album-hero-cover dp-cover-crossfade">
                    <CoverArt
                        artworkId={selectedAlbum.artworkId}
                        alt={selectedAlbum.title}
                        size={isMobile ? 184 : 96}
                        rounded={isMobile ? 'lg' : 'sm'}
                        shadow={isMobile ? 'lg' : 'none'}
                    />
                </div>
                <div class="hero-meta dp-view-enter">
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
                            onclick={() => appStore.playAlbum(selectedAlbum)}
                        >
                            <Play size={13} fill="currentColor" />
                            <span>Reproducir</span>
                        </button>
                        <button
                            class="shuffle-btn"
                            onclick={() => appStore.playAlbum(selectedAlbum, true)}
                        >
                            <Shuffle size={13} />
                            <span>Aleatorio</span>
                        </button>
                    </div>
                </div>
            </div>
            {/key}

            {#key selectedAlbum.albumKey}
            <div class="detail-tracks">
                {#each albumTracks as track, i (`${track.id}-${i}`)}
                    {@const trackArtist = formatTrackArtist(track)}
                    <div class="track-enter" style="--i: {Math.min(i, 8)}">
                        <TrackRow
                            {track}
                            index={i}
                            list={albumTracks}
                            number={track.trackNumber > 0 ? track.trackNumber : i + 1}
                            isCurrent={appStore.playback.currentTrack?.id === track.id}
                            paused={!appStore.playback.isPlaying || appStore.playback.isPaused}
                            artistLine={trackArtist !== formatAlbumArtist(selectedAlbum)
                                ? trackArtist
                                : null}
                        />
                    </div>
                {/each}
            </div>
            {/key}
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
        /* Transparent: the shell wash (browsed album) and GPU bloom (playing cover)
           both show through, as before. */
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
        padding: 4px 24px 26px;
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
        align-items: start;
        contain: layout style;
        will-change: transform;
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

    .album-hero-cover {
        position: relative;
    }

    .hero-meta {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        gap: 3px;
        animation-delay: 30ms;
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
        font-size: 12px;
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

    /* A selected album lands as a short cascade; the cap keeps long albums
       from feeling slow. Keyed remount also returns the list to the top. */
    .track-enter {
        animation: album-track-in 180ms var(--ease-out-quart) both;
        animation-delay: calc(50ms + var(--i, 0) * 16ms);
    }

    @keyframes album-track-in {
        from {
            opacity: 0;
            transform: translate3d(0, 4px, 0);
        }
        to {
            opacity: 1;
            transform: none;
        }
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
        animation: skeleton-pulse 1.4s ease-in-out infinite;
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

    .head-right {
        display: flex;
        align-items: center;
        gap: 6px;
    }

    .mobile-search-trigger {
        display: none;
    }

    .mobile-back-bar {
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
            padding: 14px 16px 10px;
        }

        .pane-title {
            font-size: 28px;
            font-weight: 700;
            letter-spacing: -0.025em;
        }

        .mobile-search-trigger {
            display: grid;
            place-items: center;
            width: 44px;
            height: 44px;
            border-radius: 50%;
            color: var(--text-primary);
            flex-shrink: 0;
        }

        .grid-scroll {
            padding: 4px 16px 28px;
            overflow-x: clip;
        }

        .skeleton-grid {
            grid-template-columns: repeat(2, minmax(0, 1fr));
            gap: 12px 10px;
            padding: 4px 16px 24px;
        }

        /* The detail arrives as a sheet, like Now Playing, instead of popping. */
        .albums-split.mobile-detail .detail-pane {
            background: var(--bg-primary);
            animation: dp-sheet-up 220ms var(--ease-out-quart) both;
        }

        .mobile-back-bar {
            display: flex;
            align-items: center;
            padding: 8px 12px 0;
            border-bottom: none;
            flex-shrink: 0;
            background: color-mix(in oklab, var(--ambient) 42%, var(--bg-primary));
        }

        .mobile-back-btn {
            display: inline-flex;
            align-items: center;
            gap: 6px;
            min-height: 44px;
            padding: 0 12px;
            border-radius: 999px;
            font-size: 14px;
            font-weight: 500;
            color: var(--text-primary);
            background: color-mix(in srgb, var(--bg-primary) 45%, transparent);
        }

        .album-hero {
            flex-direction: column;
            align-items: center;
            text-align: center;
            gap: 14px;
            padding: 12px 20px 20px;
            background:
                radial-gradient(
                    110% 80% at 50% 0%,
                    color-mix(in oklab, var(--ambient) 60%, var(--accent-color) 25%),
                    transparent 74%
                ),
                linear-gradient(180deg, color-mix(in oklab, var(--ambient) 42%, var(--bg-primary)) 0%, var(--bg-primary) 100%);
        }

        .album-hero-cover {
            border-radius: var(--cover-radius-lg);
            overflow: hidden;
        }

        .hero-meta {
            width: 100%;
            align-items: center;
            gap: 4px;
        }

        .hero-meta h2 {
            font-size: 24px;
            font-weight: 700;
            letter-spacing: -0.02em;
            white-space: normal;
            text-wrap: balance;
        }

        .hero-artist {
            font-size: 14.5px;
            font-weight: 500;
        }

        .hero-sub {
            justify-content: center;
        }

        .hero-actions {
            width: 100%;
            max-width: 360px;
            display: grid;
            grid-template-columns: 1fr 1fr;
            gap: 10px;
            margin-top: 12px;
        }

        .play-btn,
        .shuffle-btn {
            min-height: 48px;
            justify-content: center;
            padding: 0 16px;
            font-size: 14px;
        }

        .shuffle-btn {
            background: transparent;
            border: 1px solid var(--border-strong);
            color: var(--text-primary);
        }

        .detail-tracks {
            padding: 6px 10px 24px;
        }

        /* The sheet is the single entrance here; inner slots ride it. */
        .album-hero-cover,
        .hero-meta,
        .track-enter {
            animation: none;
        }
    }
</style>
