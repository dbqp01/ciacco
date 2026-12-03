<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import { ArrowLeft, ChevronRight, FolderPlus, Heart, MoreVertical, Play, Shuffle } from 'lucide-svelte';
    import { onMount, untrack } from 'svelte';
    import { formatAlbumArtist, formatDuration, formatTrackArtist } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import PlayingBars from '../components/PlayingBars.svelte';
    import { isMobileViewport } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { Album, Artist, Track } from '../types';

    const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

    let selectedAlbumKey = $state<string | null>(null);
    let mobileDetailOpen = $state(Boolean(appStore.selectedArtistName));
    let isMobile = $state(isMobileViewport());
    let artistListEl = $state<HTMLDivElement | null>(null);
    let trackScrollEl = $state<HTMLDivElement | null>(null);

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

    let artists = $derived(appStore.filteredArtists);

    let groupedArtists = $derived.by(() => {
        const groups = new Map<string, Artist[]>();
        for (const artist of artists) {
            const ch = (artist.name.trim()[0] ?? '#').toUpperCase();
            const key = /[A-Z]/.test(ch) ? ch : '#';
            const list = groups.get(key);
            if (list) list.push(artist);
            else groups.set(key, [artist]);
        }
        return Array.from(groups.entries()).sort(([a], [b]) => {
            if (a === '#') return -1;
            if (b === '#') return 1;
            return collator.compare(a, b);
        });
    });

    let selectedArtist = $derived<string | null>(
        appStore.selectedArtistName &&
            artists.some((a) => a.name === appStore.selectedArtistName)
            ? appStore.selectedArtistName
            : null,
    );

    let artistAlbums = $derived.by<Album[]>(() => {
        if (!selectedArtist) return appStore.filteredAlbums;
        const target = selectedArtist.toLowerCase();
        return appStore.filteredAlbums.filter(
            (a) =>
                a.albumArtists.some((ar) => ar.toLowerCase() === target) ||
                a.artists.some((ar) => ar.toLowerCase() === target),
        );
    });

    $effect(() => {
        if (selectedAlbumKey && !artistAlbums.some((a) => a.albumKey === selectedAlbumKey)) {
            selectedAlbumKey = null;
        }
    });

    let visibleTracks = $derived.by<Track[]>(() => {
        if (selectedAlbumKey && !appStore.searchQuery.trim()) {
            const albumList = appStore.tracksByAlbumKey.get(selectedAlbumKey) ?? [];
            if (!selectedArtist) return albumList;
            const target = selectedArtist.toLowerCase();
            return albumList.filter(
                (t) =>
                    t.artists.some((ar) => ar.toLowerCase() === target) ||
                    t.albumArtists.some((ar) => ar.toLowerCase() === target),
            );
        }

        let list = appStore.filteredTracks;
        if (selectedArtist) {
            const target = selectedArtist.toLowerCase();
            list = list.filter(
                (t) =>
                    t.artists.some((ar) => ar.toLowerCase() === target) ||
                    t.albumArtists.some((ar) => ar.toLowerCase() === target),
            );
        }
        if (selectedAlbumKey) {
            list = list.filter((t) => t.albumKey === selectedAlbumKey);
        }
        return [...list].sort((a, b) => {
            const albCmp = collator.compare(a.albumTitle, b.albumTitle);
            if (albCmp !== 0) return albCmp;
            if (a.discNumber !== b.discNumber) return a.discNumber - b.discNumber;
            if (a.trackNumber !== b.trackNumber) return a.trackNumber - b.trackNumber;
            return collator.compare(a.title, b.title);
        });
    });

    const trackVirtualizer = createVirtualizer<HTMLDivElement, HTMLDivElement>({
        count: 0,
        getScrollElement: () => trackScrollEl,
        estimateSize: () => (isMobile ? 54 : 44),
        overscan: 6,
    });

    let lastTrackCount = -1;
    let lastTrackScrollEl: HTMLDivElement | null = null;
    let lastMobile = false;

    $effect(() => {
        const count = visibleTracks.length;
        const el = trackScrollEl;
        const mobile = isMobile;
        if (count === lastTrackCount && el === lastTrackScrollEl && mobile === lastMobile) return;
        lastTrackCount = count;
        lastTrackScrollEl = el;
        lastMobile = mobile;
        untrack(() => {
            $trackVirtualizer.setOptions({
                count,
                getScrollElement: () => el,
                estimateSize: () => (mobile ? 54 : 44),
            });
            $trackVirtualizer.measure();
        });
    });

    function selectArtist(name: string | null, openDetail = true) {
        appStore.selectedArtistName = name;
        selectedAlbumKey = null;
        if (openDetail) mobileDetailOpen = true;
    }

    function jumpToLetter(letter: string) {
        const el = artistListEl?.querySelector<HTMLElement>(`[data-letter="${letter}"]`);
        el?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }

    function playShuffled(list: Track[]) {
        if (list.length === 0) return;
        const idx = Math.floor(Math.random() * list.length);
        if (!appStore.playback.isShuffled) appStore.toggleShuffle();
        void appStore.playTracks(list, idx);
    }
</script>

<section class="split-3" class:mobile-detail={mobileDetailOpen}>
    <!-- Pane 1: Artists list -->
    <div class="pane pane-side pane-artists">
        <div class="pane-head">
            <span class="pane-count tabular-num">{artists.length}</span>
            <span class="pane-title">Artists</span>
        </div>

        {#if groupedArtists.length > 4}
            <div class="jump-strip" aria-label="Jump to letter">
                {#each groupedArtists as [letter] (letter)}
                    <button class="jump-pill" onclick={() => jumpToLetter(letter)}>
                        {letter}
                    </button>
                {/each}
            </div>
        {/if}

        <div bind:this={artistListEl} class="pane-scroll">
            <button
                class="list-row"
                class:selected={selectedArtist === null}
                onclick={() => selectArtist(null)}
            >
                <span class="truncate">All Artists</span>
                <span class="row-right">
                    <span class="row-count tabular-num">{appStore.artists.length}</span>
                    <ChevronRight size={15} class="mobile-chevron" />
                </span>
            </button>

            {#if artists.length === 0}
                <div class="empty-inline">
                    <p>No artists found.</p>
                    <button class="inline-cta" onclick={() => appStore.setSection('folders')}>
                        <FolderPlus size={13} />
                        <span>Add Folder</span>
                    </button>
                </div>
            {:else}
                {#each groupedArtists as [letter, group] (letter)}
                    <div class="letter-header" data-letter={letter}>{letter}</div>
                    {#each group as artist (artist.name)}
                        <button
                            class="list-row"
                            class:selected={selectedArtist === artist.name}
                            onclick={() => selectArtist(artist.name)}
                            ondblclick={() => {
                                selectArtist(artist.name);
                                const target = artist.name.toLowerCase();
                                const tracks = appStore.tracks.filter(
                                    (t) =>
                                        t.artists.some((ar) => ar.toLowerCase() === target) ||
                                        t.albumArtists.some((ar) => ar.toLowerCase() === target),
                                );
                                if (tracks.length > 0) void appStore.playTracks(tracks, 0);
                            }}
                        >
                            <span class="truncate">{artist.name}</span>
                            <span class="row-right">
                                <span class="row-count tabular-num">{artist.trackCount}</span>
                                <ChevronRight size={15} class="mobile-chevron" />
                            </span>
                        </button>
                    {/each}
                {/each}
            {/if}
        </div>
    </div>

    <!-- Mobile drill-down back bar (hidden on desktop) -->
    <div class="mobile-back-bar">
        <button
            class="mobile-back-btn"
            onclick={() => {
                mobileDetailOpen = false;
                selectedAlbumKey = null;
            }}
        >
            <ArrowLeft size={18} />
            <span>Artists</span>
        </button>
        <span class="mobile-detail-title truncate">{selectedArtist ?? 'All Artists'}</span>
    </div>

    <!-- Pane 2: Albums of selected artist -->
    <div class="pane pane-center pane-albums">
        <div class="pane-head">
            <span class="pane-count tabular-num">{artistAlbums.length}</span>
            <span class="pane-title">Albums</span>
            {#if selectedAlbumKey}
                <button
                    class="clear-filter"
                    onclick={() => {
                        selectedAlbumKey = null;
                    }}
                >
                    Show all
                </button>
            {/if}
        </div>

        <div class="pane-scroll album-grid-wrap">
            {#if artistAlbums.length === 0}
                <div class="empty-inline">No albums to display.</div>
            {:else}
                <div class="album-grid">
                    {#each artistAlbums as album (album.albumKey)}
                        <div
                            class="album-tile"
                            class:selected={selectedAlbumKey === album.albumKey}
                            role="button"
                            tabindex="0"
                            onclick={() => {
                                selectedAlbumKey =
                                    selectedAlbumKey === album.albumKey ? null : album.albumKey;
                            }}
                            ondblclick={() => {
                                const list = appStore.tracksByAlbumKey.get(album.albumKey) ?? [];
                                if (list.length > 0) void appStore.playTracks(list, 0);
                            }}
                            onkeydown={(e) => {
                                if (e.key === 'Enter') {
                                    selectedAlbumKey =
                                        selectedAlbumKey === album.albumKey ? null : album.albumKey;
                                }
                            }}
                        >
                            <div class="cover-box">
                                <CoverArt
                                    artworkId={album.artworkId}
                                    alt={album.title}
                                    rounded="sm"
                                    shadow="sm"
                                />
                            </div>
                            <div class="album-title truncate" title={album.title}>
                                {album.title || 'Unknown Album'}
                            </div>
                            <div class="album-sub truncate">
                                {album.year > 0 ? album.year : formatAlbumArtist(album)}
                            </div>
                        </div>
                    {/each}
                </div>
            {/if}
        </div>
    </div>

    <!-- Pane 3: Virtualized tracks of selected artist / album -->
    <div class="pane pane-side pane-right">
        <div class="pane-head">
            <span class="pane-count tabular-num">{visibleTracks.length}</span>
            <span class="pane-title">Tracks</span>
            {#if visibleTracks.length > 0}
                <div class="head-actions">
                    <button
                        class="mini-btn accent-transition"
                        title="Play all"
                        onclick={() => void appStore.playTracks(visibleTracks, 0)}
                    >
                        <Play size={12} fill="currentColor" />
                        <span>Play</span>
                    </button>
                    <button
                        class="mini-icon"
                        title="Shuffle"
                        aria-label="Shuffle tracks"
                        onclick={() => playShuffled(visibleTracks)}
                    >
                        <Shuffle size={13} />
                    </button>
                </div>
            {/if}
        </div>

        {#if visibleTracks.length === 0}
            <div class="empty-inline">No tracks found.</div>
        {:else}
            <div bind:this={trackScrollEl} class="virtual-track-scroll">
                <div
                    class="virtual-track-inner"
                    style="height: {$trackVirtualizer.getTotalSize()}px;"
                >
                    {#each $trackVirtualizer.getVirtualItems() as row (row.key)}
                        {@const track = visibleTracks[row.index]}
                        {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
                        <div
                            class="track-row"
                            class:current={isCurrent}
                            style="height: {row.size}px; transform: translate3d(0, {row.start}px, 0);"
                            role="button"
                            tabindex="0"
                            onclick={() => void appStore.playTracks(visibleTracks, row.index)}
                            oncontextmenu={(e) =>
                                appStore.openTrackContextMenu(e, track, visibleTracks)}
                            onkeydown={(e) => {
                                if (e.key === 'Enter') {
                                    void appStore.playTracks(visibleTracks, row.index);
                                }
                            }}
                        >
                            <span class="t-num tabular-num">
                                {#if isCurrent}
                                    <PlayingBars
                                        paused={!appStore.playback.isPlaying || appStore.playback.isPaused}
                                    />
                                {:else}
                                    {track.trackNumber > 0 ? track.trackNumber : row.index + 1}
                                {/if}
                            </span>
                            <div class="t-info">
                                <div class="t-title truncate">{track.title || track.fileName}</div>
                                <div class="t-sub truncate">{formatTrackArtist(track)}</div>
                            </div>
                            <button
                                class="love-btn"
                                class:loved={track.love === 1}
                                aria-label={track.love === 1 ? 'Unlove track' : 'Love track'}
                                onclick={(e) => {
                                    e.stopPropagation();
                                    void appStore.toggleTrackLove(track);
                                }}
                            >
                                <Heart
                                    size={13}
                                    fill={track.love === 1 ? 'currentColor' : 'none'}
                                />
                            </button>
                            <span class="t-dur tabular-num">{formatDuration(track.durationMs)}</span>
                            <button
                                class="mobile-more-btn"
                                aria-label="Track options"
                                onclick={(e) =>
                                    appStore.openTrackContextMenu(e, track, visibleTracks)}
                            >
                                <MoreVertical size={16} />
                            </button>
                        </div>
                    {/each}
                </div>
            </div>
        {/if}
    </div>
</section>

<style>
    .split-3 {
        display: grid;
        grid-template-columns: 240px minmax(260px, 1.05fr) minmax(290px, 1.35fr);
        height: 100%;
        width: 100%;
        overflow: hidden;
    }

    .pane {
        display: flex;
        flex-direction: column;
        height: 100%;
        min-width: 0;
        overflow: hidden;
    }

    .pane-side {
        background: var(--bg-side-pane);
    }

    .pane-right {
        background: var(--bg-side-pane);
    }

    .pane-center {
        background: var(--bg-primary);
    }

    .pane-head {
        display: flex;
        align-items: baseline;
        gap: 8px;
        padding: 14px 16px 10px;
        flex-shrink: 0;
    }

    .pane-count {
        font-size: 14px;
        font-weight: 500;
        color: var(--accent-color);
    }

    .pane-title {
        font-size: 15px;
        font-weight: 300;
        letter-spacing: -0.005em;
        color: var(--text-secondary);
    }

    .clear-filter {
        margin-left: auto;
        font-size: 11.5px;
        color: var(--accent-color);
        padding: 2px 6px;
        border-radius: var(--radius-sm);
    }

    .clear-filter:hover {
        background: var(--accent-color-subtle);
    }

    .head-actions {
        margin-left: auto;
        display: flex;
        align-items: center;
        gap: 4px;
    }

    .mini-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 4px 10px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent, #ffffff);
        font-size: 11.5px;
        font-weight: 600;
    }

    .mini-btn:hover {
        background: var(--accent-color-hover);
    }

    .mini-icon {
        width: 26px;
        height: 26px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .mini-icon:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .jump-strip {
        display: flex;
        flex-wrap: wrap;
        gap: 2px;
        padding: 0 12px 8px;
        flex-shrink: 0;
    }

    .jump-pill {
        min-width: 20px;
        height: 20px;
        font-size: 10.5px;
        font-weight: 600;
        color: var(--text-muted);
        border-radius: 3px;
        display: grid;
        place-items: center;
    }

    .jump-pill:hover {
        background: var(--accent-color-subtle);
        color: var(--accent-color);
    }

    .pane-scroll {
        flex: 1;
        overflow-y: auto;
        padding: 0 8px 14px;
    }

    .letter-header {
        font-size: 16px;
        font-weight: 300;
        color: var(--accent-color);
        padding: 12px 8px 4px;
    }

    .list-row {
        width: 100%;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
        padding: 6px 8px;
        border-radius: var(--radius-sm);
        font-size: 13px;
        color: var(--text-primary);
        text-align: left;
    }

    .list-row:hover {
        background: var(--bg-hover);
    }

    .list-row.selected {
        background: var(--accent-color-muted);
        color: var(--accent-color);
        font-weight: 600;
    }

    .row-count {
        font-size: 11px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .album-grid-wrap {
        padding: 4px 16px 18px;
    }

    .album-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(122px, 1fr));
        gap: 16px 14px;
    }

    .album-tile {
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 6px;
        border-radius: var(--radius-md);
        cursor: pointer;
        border: 1px solid transparent;
        content-visibility: auto;
        contain-intrinsic-size: auto 176px;
        transition:
            transform 180ms var(--ease-out-quart),
            background-color 150ms var(--ease-out-quart),
            border-color 150ms var(--ease-out-quart);
    }

    .album-tile:hover {
        background: var(--bg-hover);
        transform: translateY(-3px);
    }

    .album-tile.selected {
        background: var(--accent-soft);
        border-color: var(--accent-ring);
    }

    .cover-box {
        width: 100%;
    }

    .album-title {
        font-size: 12.5px;
        font-weight: 500;
        color: var(--text-primary);
        line-height: 1.3;
    }

    .album-sub {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .virtual-track-scroll {
        flex: 1;
        overflow-y: auto;
        position: relative;
        overflow-anchor: none;
        contain: strict;
        padding: 0 8px 14px;
    }

    .virtual-track-inner {
        position: relative;
        width: 100%;
    }

    .track-row {
        position: absolute;
        top: 0;
        left: 0;
        width: 100%;
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 0 8px;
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

    .track-row.current .t-title,
    .track-row.current .t-num {
        color: var(--accent-color);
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
        color: var(--text-primary);
    }

    .t-sub {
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
    .love-btn.loved {
        opacity: 1;
    }

    .love-btn.loved {
        color: var(--color-love, #f43f5e);
    }

    .t-dur {
        font-size: 11.5px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .empty-inline {
        padding: 28px 12px;
        text-align: center;
        font-size: 12.5px;
        color: var(--text-muted);
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
    }

    .inline-cta {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 5px 10px;
        border-radius: 999px;
        background: var(--accent-color-subtle);
        color: var(--accent-color);
        font-size: 12px;
        font-weight: 600;
    }

    .inline-cta:hover {
        background: var(--accent-color-muted);
    }

    .row-right {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        flex-shrink: 0;
    }

    .mobile-back-bar,
    .mobile-more-btn,
    :global(.mobile-chevron) {
        display: none;
    }

    @media (max-width: 768px) {
        .split-3 {
            display: flex;
            flex-direction: column;
            overflow-x: clip;
            max-width: 100%;
            min-width: 0;
        }

        .split-3:not(.mobile-detail) .mobile-back-bar,
        .split-3:not(.mobile-detail) .pane-albums,
        .split-3:not(.mobile-detail) .pane-right {
            display: none;
        }

        .split-3.mobile-detail .pane-artists {
            display: none;
        }

        .pane-artists {
            flex: 1;
            background: var(--bg-primary);
        }

        .list-row {
            min-height: 46px;
            padding: 8px 10px;
            font-size: 14px;
        }

        .jump-pill {
            min-width: 26px;
            height: 26px;
            font-size: 11px;
        }

        :global(.mobile-chevron) {
            display: block;
            color: var(--text-muted);
        }

        .mobile-back-bar {
            display: flex;
            align-items: center;
            gap: 8px;
            padding: 4px 12px 4px 6px;
            background: var(--bg-side-pane);
            border-bottom: 1px solid var(--border-subtle);
            flex-shrink: 0;
        }

        .mobile-back-btn {
            display: inline-flex;
            align-items: center;
            gap: 6px;
            min-height: 44px;
            padding: 0 8px;
            color: var(--accent-color);
            font-size: 14px;
            font-weight: 500;
            flex-shrink: 0;
        }

        .mobile-detail-title {
            font-size: 14.5px;
            font-weight: 500;
            color: var(--text-primary);
            min-width: 0;
        }

        /* Compact horizontal album strip above tracks on mobile detail */
        .pane-albums {
            height: auto;
            flex-shrink: 0;
            border-bottom: 1px solid var(--border-subtle);
        }

        .pane-albums .pane-head {
            padding: 10px 14px 4px;
        }

        .album-grid-wrap {
            overflow-x: auto;
            overflow-y: hidden;
            padding: 4px 12px 10px;
        }

        .album-grid {
            display: flex;
            flex-direction: row;
            gap: 10px;
        }

        .album-tile {
            flex: 0 0 112px;
            width: 112px;
        }

        .pane-right {
            flex: 1;
            min-height: 0;
            background: var(--bg-primary);
        }

        .pane-right .pane-head {
            padding: 10px 14px 6px;
        }

        .mini-btn {
            min-height: 34px;
            padding: 4px 12px;
        }

        .mini-icon {
            width: 36px;
            height: 36px;
        }

        .t-num,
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
