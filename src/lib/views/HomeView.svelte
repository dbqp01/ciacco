<script lang="ts">
    import {
        ChevronLeft,
        ChevronRight,
        Clock,
        Flame,
        AudioLines,
        Disc3,
        FolderPlus,
        Heart,
        MoreVertical,
        Play,
        Shuffle,
    } from 'lucide-svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import { prefersReducedMotion } from '../mobile';
    import PlayingBars from '../components/PlayingBars.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Track } from '../types';

    let recentRailEl = $state<HTMLDivElement | null>(null);

    let isPaused = $derived(!appStore.playback.isPlaying || appStore.playback.isPaused);
    let stats = $derived(appStore.libraryStats);

    // Fallback to recently added tracks if no listening history exists yet
    let recentTracks = $derived.by<Track[]>(() => {
        if (appStore.recentlyPlayed.length > 0) return appStore.recentlyPlayed;
        return [...appStore.tracks]
            .sort((a, b) => (b.dateAdded || 0) - (a.dateAdded || 0))
            .slice(0, 14);
    });

    let hasRecentHistory = $derived(appStore.recentlyPlayed.length > 0);
    let heavyRotation = $derived(appStore.mostPlayed.slice(0, 12));
    let lovedTracks = $derived(appStore.lovedTracks);

    function shuffleAll() {
        if (appStore.tracks.length === 0) return;
        const idx = Math.floor(Math.random() * appStore.tracks.length);
        if (!appStore.playback.isShuffled) appStore.toggleShuffle();
        void appStore.playTracks(appStore.tracks, idx);
    }

    function playFavorites() {
        if (lovedTracks.length === 0) return;
        void appStore.playTracks(lovedTracks, 0);
    }

    function scrollRail(dir: -1 | 1) {
        if (!recentRailEl) return;
        recentRailEl.scrollBy({ left: dir * 420, behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
    }
</script>

<section class="home-view">
    <div class="home-inner">
        {#if appStore.tracks.length === 0 && !appStore.isLoadingLibrary}
            <div class="empty-home">
                <div class="empty-copy">
                    <h1>Your music, your library</h1>
                    <p class="empty-lede">
                        Point Dopamine at the folders where your music lives. It reads the tags you
                        already have, builds the covers, and keeps the queue where you left it.
                    </p>
                    <button class="hero-primary accent-transition" onclick={() => appStore.setSection('folders')}>
                        <FolderPlus size={15} />
                        <span>Add music folder</span>
                    </button>
                </div>

                <ul class="empty-notes">
                    <li>
                        <Clock size={15} />
                        <span>Recently played and heavy rotation, built from your listening</span>
                    </li>
                    <li>
                        <Disc3 size={15} />
                        <span>Cover art read from the files, not a placeholder</span>
                    </li>
                    <li>
                        <AudioLines size={15} />
                        <span>Synced lyrics and a 10-band equalizer</span>
                    </li>
                </ul>
            </div>
        {:else}
            <!-- Hero quick-actions strip -->
            <header class="hero-strip">
                <div class="hero-left">
                    <h1>Your Music</h1>
                    <p class="library-summary tabular-num">
                        <span>{stats.trackCount.toLocaleString()} tracks</span>
                        <span>{stats.albumCount.toLocaleString()} albums</span>
                        <span>{stats.artistCount.toLocaleString()} artists</span>
                        <span>{stats.totalHours} hrs</span>
                    </p>
                </div>

                <div class="hero-actions">
                    <button
                        class="hero-primary accent-transition"
                        disabled={appStore.tracks.length === 0}
                        onclick={shuffleAll}
                    >
                        <Shuffle size={15} />
                        <span>Shuffle All</span>
                    </button>
                    <button
                        class="hero-secondary"
                        disabled={lovedTracks.length === 0}
                        onclick={playFavorites}
                    >
                        <Heart
                            size={14}
                            fill={lovedTracks.length > 0 ? 'currentColor' : 'none'}
                        />
                        <span>Favorites ({lovedTracks.length})</span>
                    </button>
                </div>
            </header>

            <!-- Recently Played horizontal cover rail -->
            {#if recentTracks.length > 0}
                <section class="home-section">
                    <div class="section-head">
                        <div class="section-title">
                            <Clock size={15} class="section-icon" />
                            <h2>{hasRecentHistory ? 'Recently Played' : 'Recently Added'}</h2>
                        </div>
                        <div class="rail-nav">
                            <button
                                class="rail-btn"
                                aria-label="Scroll left"
                                onclick={() => scrollRail(-1)}
                            >
                                <ChevronLeft size={15} />
                            </button>
                            <button
                                class="rail-btn"
                                aria-label="Scroll right"
                                onclick={() => scrollRail(1)}
                            >
                                <ChevronRight size={15} />
                            </button>
                        </div>
                    </div>

                    <div bind:this={recentRailEl} class="cover-rail">
                        {#each recentTracks as track, i (`recent-${track.id}-${i}`)}
                            {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
                            <div
                                class="rail-card"
                                class:current={isCurrent}
                                role="button"
                                tabindex="0"
                                onclick={() => void appStore.playTracks(recentTracks, i)}
                                oncontextmenu={(e) =>
                                    appStore.openTrackContextMenu(e, track, recentTracks)}
                                onkeydown={(e) => {
                                    if (e.key === 'Enter') {
                                        void appStore.playTracks(recentTracks, i);
                                    }
                                }}
                            >
                                <div class="card-cover">
                                    <CoverArt
                                        artworkId={track.artworkId}
                                        alt={track.albumTitle || track.title}
                                        rounded="md"
                                    />
                                    <button
                                        class="card-play accent-transition"
                                        aria-label={`Play ${track.title || track.fileName}`}
                                        onclick={(e) => {
                                            e.stopPropagation();
                                            void appStore.playTracks(recentTracks, i);
                                        }}
                                    >
                                        <Play size={15} fill="currentColor" />
                                    </button>
                                </div>
                                <div class="card-title truncate">{track.title || track.fileName}</div>
                                <div class="card-sub truncate">{formatTrackArtist(track)}</div>
                            </div>
                        {/each}
                    </div>
                </section>
            {/if}

            <!-- Most Played (Heavy Rotation) cover grid -->
            {#if heavyRotation.length > 0}
                <section class="home-section">
                    <div class="section-head">
                        <div class="section-title">
                            <Flame size={15} class="section-icon" />
                            <h2>Heavy Rotation</h2>
                        </div>
                        <span class="section-meta tabular-num">
                            Top {heavyRotation.length} most played
                        </span>
                    </div>

                    <div class="rotation-grid">
                        {#each heavyRotation as track, i (`heavy-${track.id}-${i}`)}
                            {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
                            <div
                                class="rotation-card"
                                class:current={isCurrent}
                                role="button"
                                tabindex="0"
                                onclick={() => void appStore.playTracks(heavyRotation, i)}
                                oncontextmenu={(e) =>
                                    appStore.openTrackContextMenu(e, track, heavyRotation)}
                                onkeydown={(e) => {
                                    if (e.key === 'Enter') {
                                        void appStore.playTracks(heavyRotation, i);
                                    }
                                }}
                            >
                                <div class="card-cover">
                                    <CoverArt
                                        artworkId={track.artworkId}
                                        alt={track.albumTitle || track.title}
                                        rounded="md"
                                    />
                                    <span class="play-count-badge tabular-num">
                                        {track.playCount}×
                                    </span>
                                    <button
                                        class="card-play accent-transition"
                                        aria-label={`Play ${track.title || track.fileName}`}
                                        onclick={(e) => {
                                            e.stopPropagation();
                                            void appStore.playTracks(heavyRotation, i);
                                        }}
                                    >
                                        <Play size={15} fill="currentColor" />
                                    </button>
                                </div>
                                <div class="card-title truncate">{track.title || track.fileName}</div>
                                <div class="card-sub truncate">{formatTrackArtist(track)}</div>
                            </div>
                        {/each}
                    </div>
                </section>
            {/if}

            <!-- Favorites (Loved Tracks) compact quick-play list -->
            <section class="home-section">
                <div class="section-head">
                    <div class="section-title">
                        <Heart size={15} class="section-icon love-glyph" />
                        <h2>Favorites</h2>
                    </div>
                    {#if lovedTracks.length > 0}
                        <button class="section-action" onclick={playFavorites}>
                            <Play size={12} fill="currentColor" />
                            <span>Play all</span>
                        </button>
                    {/if}
                </div>

                {#if lovedTracks.length === 0}
                    <div class="loved-empty">
                        Click the heart icon on any track to build your Favorites list.
                    </div>
                {:else}
                    <div class="loved-list">
                        {#each lovedTracks.slice(0, 12) as track, i (`loved-${track.id}-${i}`)}
                            {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
                            <div
                                class="loved-row"
                                class:current={isCurrent}
                                role="button"
                                tabindex="0"
                                onclick={() => void appStore.playTracks(lovedTracks, i)}
                                oncontextmenu={(e) =>
                                    appStore.openTrackContextMenu(e, track, lovedTracks)}
                                onkeydown={(e) => {
                                    if (e.key === 'Enter') {
                                        void appStore.playTracks(lovedTracks, i);
                                    }
                                }}
                            >
                                <span class="loved-idx tabular-num">
                                    {#if isCurrent}
                                        <PlayingBars paused={isPaused} />
                                    {:else}
                                        {i + 1}
                                    {/if}
                                </span>
                                <CoverArt artworkId={track.artworkId} size={34} rounded="sm" />
                                <div class="loved-meta">
                                    <div class="loved-title truncate">
                                        {track.title || track.fileName}
                                    </div>
                                    <div class="loved-sub truncate">
                                        {formatTrackArtist(track)}
                                        {#if track.albumTitle}
                                            · {track.albumTitle}
                                        {/if}
                                    </div>
                                </div>
                                <button
                                    class="loved-heart"
                                    aria-label="Remove from favorites"
                                    onclick={(e) => {
                                        e.stopPropagation();
                                        void appStore.toggleTrackLove(track);
                                    }}
                                >
                                    <Heart size={13} fill="currentColor" />
                                </button>
                                <span class="loved-dur tabular-num">
                                    {formatDuration(track.durationMs)}
                                </span>
                                <button
                                    class="mobile-more-btn"
                                    aria-label="Track options"
                                    onclick={(e) => appStore.openTrackContextMenu(e, track, lovedTracks)}
                                >
                                    <MoreVertical size={16} />
                                </button>
                            </div>
                        {/each}
                    </div>
                {/if}
            </section>
        {/if}
    </div>
</section>

<style>
    .home-view {
        height: 100%;
        overflow-y: auto;
        background: var(--bg-primary);
        padding: 20px 26px 32px;
    }

    .home-inner {
        max-width: 1220px;
        min-height: 100%;
        margin: 0 auto;
        display: flex;
        flex-direction: column;
        gap: 26px;
    }

    .hero-strip {
        display: flex;
        align-items: flex-end;
        justify-content: space-between;
        flex-wrap: wrap;
        gap: 16px;
        padding: 20px 22px;
        border-radius: var(--radius-lg);
        background: var(--bg-side-pane);
    }

    h1 {
        font-size: 26px;
        font-weight: 300;
        letter-spacing: -0.02em;
        line-height: 1.15;
        text-wrap: balance;
        overflow-wrap: break-word;
        min-width: 0;
    }

    .library-summary {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 4px 10px;
        margin-top: 4px;
        font-size: 12px;
        color: var(--text-secondary);
    }

    .library-summary span + span {
        padding-left: 10px;
        border-left: 1px solid var(--border-strong);
    }

    .hero-actions {
        display: flex;
        align-items: center;
        gap: 10px;
    }

    .hero-primary {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        padding: 8px 18px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12.5px;
        font-weight: 600;
        white-space: nowrap;
    }

    .hero-primary:hover:not(:disabled) {
        background: var(--accent-color-hover);
        transform: translateY(-1px);
    }

    .hero-secondary {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        padding: 8px 16px;
        border-radius: 999px;
        background: transparent;
        border: 1px solid var(--border-strong);
        color: var(--text-primary);
        font-size: 12.5px;
        font-weight: 500;
        white-space: nowrap;
    }

    .hero-secondary:hover:not(:disabled) {
        border-color: var(--accent-ring);
        color: var(--accent-text);
    }

    .home-section {
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    .section-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
    }

    .section-title {
        display: flex;
        align-items: center;
        gap: 8px;
    }

    .section-title :global(.section-icon) {
        color: var(--accent-text);
    }

    .section-title :global(.love-glyph) {
        color: var(--color-love);
    }

    h2 {
        font-size: 17px;
        font-weight: 400;
        letter-spacing: -0.01em;
        text-wrap: balance;
        overflow-wrap: break-word;
        min-width: 0;
    }

    .section-meta {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .section-action {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 4px 12px;
        border-radius: 999px;
        background: var(--accent-soft);
        color: var(--accent-text);
        font-size: 12px;
        font-weight: 500;
    }

    .section-action:hover {
        background: var(--accent-color-muted);
    }

    .rail-nav {
        display: flex;
        align-items: center;
        gap: 4px;
    }

    .rail-btn {
        width: 28px;
        height: 28px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--bg-side-pane);
        color: var(--text-secondary);
        border: 1px solid var(--border-subtle);
    }

    .rail-btn:hover {
        color: var(--text-primary);
        background: var(--bg-elevated);
    }

    .cover-rail {
        display: flex;
        gap: 14px;
        overflow-x: auto;
        padding: 4px 2px 10px;
        scroll-behavior: smooth;
    }

    .rail-card {
        flex: 0 0 152px;
        width: 152px;
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 7px;
        border-radius: var(--radius-md);
        cursor: pointer;
        border: 1px solid transparent;
        transition:
            transform 180ms var(--ease-out-quart),
            background-color 160ms var(--ease-out-quart);
    }

    .rail-card:hover,
    .rotation-card:hover {
        background: var(--bg-hover);
        transform: translateY(-3px);
    }

    .rail-card.current,
    .rotation-card.current {
        background: var(--accent-soft);
        border-color: var(--accent-ring);
    }

    .rotation-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(148px, 1fr));
        gap: 14px;
    }

    .rotation-card {
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 7px;
        min-width: 0;
        overflow: hidden;
        border-radius: var(--radius-md);
        cursor: pointer;
        border: 1px solid transparent;
        transition:
            transform 180ms var(--ease-out-quart),
            background-color 160ms var(--ease-out-quart);
    }

    .card-cover {
        position: relative;
        width: 100%;
    }

    .play-count-badge {
        position: absolute;
        left: 7px;
        top: 7px;
        padding: 2px 7px;
        border-radius: 999px;
        font-size: 11px;
        font-weight: 600;
        background: var(--bg-header);
        color: var(--text-primary);
    }

    .card-play {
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
        transition: transform 170ms var(--ease-out-quart);
    }

    .card-play:hover {
        background: var(--accent-color-hover);
        transform: scale(1.08);
    }

    .card-title {
        font-size: 13px;
        font-weight: 500;
        color: var(--text-primary);
    }

    .card-sub {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .loved-list {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
        gap: 4px 12px;
        background: var(--bg-side-pane);
        border-radius: var(--radius-md);
        padding: 8px;
    }

    .loved-row {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 6px 8px;
        border-radius: var(--radius-sm);
        cursor: pointer;
    }

    .loved-row:hover {
        background: var(--bg-hover);
    }

    .loved-row.current {
        background: var(--accent-color-subtle);
    }

    .loved-row.current .loved-title {
        color: var(--accent-text);
        font-weight: 600;
    }

    .loved-idx {
        width: 22px;
        display: inline-flex;
        justify-content: flex-end;
        font-size: 11.5px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .loved-meta {
        flex: 1;
        min-width: 0;
    }

    .loved-title {
        font-size: 13px;
        font-weight: 500;
    }

    .loved-sub {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .loved-heart {
        width: 24px;
        height: 24px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--color-love);
        flex-shrink: 0;
    }

    .loved-heart:hover {
        background: var(--bg-active);
    }

    .loved-dur {
        font-size: 11.5px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .loved-empty {
        padding: 18px;
        border-radius: var(--radius-md);
        background: var(--bg-side-pane);
        color: var(--text-muted);
        font-size: 12.5px;
    }

    .empty-home {
        flex: 1;
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 56px;
        padding: 24px;
        flex-wrap: wrap;
    }

    .empty-copy {
        max-width: 430px;
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 14px;
    }

    .empty-copy h1 {
        font-size: 28px;
        font-weight: 600;
        letter-spacing: -0.025em;
        line-height: 1.12;
        text-wrap: balance;
    }

    .empty-lede {
        font-size: 13.5px;
        line-height: 1.55;
        color: var(--text-secondary);
        text-wrap: pretty;
    }

    .empty-notes {
        list-style: none;
        display: flex;
        flex-direction: column;
        gap: 2px;
        max-width: 360px;
        border-radius: var(--radius-lg);
        background: var(--bg-side-pane);
        padding: 6px;
    }

    .empty-notes li {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 12px 14px;
        border-radius: var(--radius-md);
        font-size: 12.5px;
        line-height: 1.4;
        color: var(--text-secondary);
    }

    .empty-notes :global(svg) {
        flex-shrink: 0;
        color: var(--text-muted);
    }

    .mobile-more-btn {
        display: none;
    }

    @media (max-width: 768px) {
        .home-view {
            padding: 16px 16px 28px;
            overflow-x: clip;
            max-width: 100%;
        }

        .home-inner {
            gap: 20px;
            min-width: 0;
            max-width: 100%;
        }

        .hero-strip {
            padding: 16px;
            gap: 12px;
        }

        .empty-home {
            flex-direction: column;
            align-items: flex-start;
            gap: 24px;
        }

        .empty-copy h1 {
            font-size: 24px;
        }

        h1 {
            font-size: 22px;
        }

        .hero-actions {
            width: 100%;
            flex-wrap: wrap;
        }

        .hero-primary,
        .hero-secondary {
            min-height: 40px;
            flex: 1;
            justify-content: center;
        }

        .rail-nav {
            display: none;
        }

        .rail-card {
            flex: 0 0 134px;
            width: 134px;
        }

        .rotation-grid {
            grid-template-columns: repeat(2, 1fr);
            gap: 10px;
        }

        .loved-list {
            grid-template-columns: 1fr;
            padding: 6px;
        }

        .loved-row {
            min-height: 52px;
            padding: 6px;
        }

        .loved-idx,
        .loved-heart {
            display: none;
        }

        .mobile-more-btn {
            display: grid;
            place-items: center;
            width: 40px;
            height: 40px;
            border-radius: 50%;
            color: var(--text-muted);
            flex-shrink: 0;
        }
    }
</style>
