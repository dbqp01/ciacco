<script lang="ts">
    import {
        ArrowLeft,
        Disc3,
        Heart,
        ListMusic,
        Minimize2,
        Minus,
        SlidersVertical,
        Square,
        Star,
        X,
    } from 'lucide-svelte';
    import { onMount } from 'svelte';
    import {
        closeWindow,
        formatTrackArtist,
        minimizeWindow,
        resolveArtworkUrl,
        toggleMaximizeWindow,
    } from '../api';
    import ArtistInfoPanel from '../components/ArtistInfoPanel.svelte';
    import CoverArt from '../components/CoverArt.svelte';
    import PlaybackBar from '../components/PlaybackBar.svelte';
    import QueueDrawer from '../components/QueueDrawer.svelte';
    import SyncedLyrics from '../components/SyncedLyrics.svelte';
    import VisualizerCanvas from '../components/VisualizerCanvas.svelte';
    import { isAndroidUA } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { NowPlayingTab } from '../types';

    const mobileTabs: { id: NowPlayingTab; label: string }[] = [
        { id: 'cover', label: 'Cover' },
        { id: 'lyrics', label: 'Lyrics' },
        { id: 'artist', label: 'Artist' },
        { id: 'visualizer', label: 'Visualizer' },
    ];

    interface Props {
        onBack: () => void;
    }

    let { onBack }: Props = $props();

    let coverLightboxOpen = $state(false);

    // Legacy immersion: the chrome retreats after five idle seconds, the art stays.
    const IDLE_MS = 5000;
    let chromeIdle = $state(false);
    let idleTimer: ReturnType<typeof setTimeout> | null = null;

    function wakeChrome() {
        if (chromeIdle) chromeIdle = false;
        if (idleTimer) clearTimeout(idleTimer);
        idleTimer = setTimeout(() => {
            if (!appStore.queueDrawerOpen && !appStore.eqModalOpen) chromeIdle = true;
        }, IDLE_MS);
    }

    onMount(() => {
        wakeChrome();
        window.addEventListener('pointermove', wakeChrome, { passive: true });
        window.addEventListener('pointerdown', wakeChrome, { passive: true });
        window.addEventListener('keydown', wakeChrome);
        return () => {
            if (idleTimer) clearTimeout(idleTimer);
            window.removeEventListener('pointermove', wakeChrome);
            window.removeEventListener('pointerdown', wakeChrome);
            window.removeEventListener('keydown', wakeChrome);
        };
    });

    function rateTrack(event: MouseEvent, star: number) {
        if (!track) return;
        const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
        const half = event.clientX < rect.left + rect.width / 2;
        const value = (star - 1) * 2 + (half ? 1 : 2);
        void appStore.setTrackRatingValue(track, value === track.rating ? 0 : value);
    }

    function starFill(star: number): number {
        const rating = track?.rating ?? 0;
        if (rating >= star * 2) return 100;
        if (rating >= star * 2 - 1) return 50;
        return 0;
    }

    // Mobile: a horizontal swipe moves between the four Now Playing panels.
    let touchX = 0;
    let touchY = 0;

    function onNpTouchStart(event: TouchEvent) {
        const touch = event.touches[0];
        if (!touch) return;
        touchX = touch.clientX;
        touchY = touch.clientY;
    }

    function onNpTouchEnd(event: TouchEvent) {
        const touch = event.changedTouches[0];
        if (!touch) return;
        const dx = touch.clientX - touchX;
        const dy = touch.clientY - touchY;
        if (Math.abs(dx) < 64 || Math.abs(dx) < Math.abs(dy) * 1.4) return;
        const idx = mobileTabs.findIndex((tab) => tab.id === appStore.nowPlayingTab);
        if (idx < 0) return;
        const next = Math.max(0, Math.min(mobileTabs.length - 1, idx + (dx < 0 ? 1 : -1)));
        if (next !== idx) appStore.nowPlayingTab = mobileTabs[next].id;
    }

    let track = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);
    let primaryArtist = $derived(track ? track.artists[0] ?? track.albumArtists[0] ?? '' : '');
    let backdropUrl = $derived(resolveArtworkUrl(track?.artworkId));

    let localArtistStats = $derived.by(() => {
        if (!primaryArtist) return { albumCount: 0, trackCount: 0 };
        const target = primaryArtist.toLowerCase();
        const found = appStore.artists.find((a) => a.name.toLowerCase() === target);
        if (found) return { albumCount: found.albumCount, trackCount: found.trackCount };
        const tracks = appStore.tracks.filter(
            (t) =>
                t.artists.some((ar) => ar.toLowerCase() === target) ||
                t.albumArtists.some((ar) => ar.toLowerCase() === target),
        );
        const albums = new Set(tracks.map((t) => t.albumKey));
        return { albumCount: albums.size, trackCount: tracks.length };
    });

    let lyricsSourceLabel = $derived.by(() => {
        const lyr = appStore.lyrics;
        if (!lyr || lyr.source === 'none') return 'No lyrics';
        if (lyr.source === 'embedded') return 'Embedded lyrics';
        if (lyr.source === 'lrc') return 'Local .lrc';
        return 'LRCLIB';
    });
</script>

<div class="now-playing-shell dp-np-enter" class:chrome-idle={chromeIdle}>
    <!-- Configurable Now Playing Backdrop: Blurred Cover | Ambient Gradient | Minimal Solid -->
    <div class="backdrop-layer" aria-hidden="true">
        {#if appStore.nowPlayingBackdrop === 'blurred'}
            {#if backdropUrl}
                <div
                    class="backdrop-img"
                    class:light={appStore.effectiveTheme === 'light'}
                    style={`background-image: url("${backdropUrl.replace(/"/g, '\\"')}")`}
                ></div>
            {:else}
                <div class="backdrop-fallback"></div>
            {/if}
            <div class="backdrop-scrim" class:light={appStore.effectiveTheme === 'light'}></div>
        {:else if appStore.nowPlayingBackdrop === 'gradient'}
            <div class="backdrop-ambient"></div>
        {:else}
            <div class="backdrop-solid"></div>
        {/if}
    </div>

    <!-- Floating minimalist top bar: iconic square ← back button + mobile view switcher pills + drag area + window controls -->
    <header class="np-topbar" class:android-ua={isAndroidUA}>
        <button
            class="square-btn back-btn"
            title="Back to Collection (Esc)"
            aria-label="Back to Collection"
            onclick={onBack}
        >
            <ArrowLeft size={18} />
        </button>

        <!-- Mobile view switcher pills (hidden on desktop) -->
        <div class="mobile-np-pills" role="tablist" aria-label="Now Playing views">
            {#each mobileTabs as tab (tab.id)}
                <button
                    class="np-pill"
                    class:active={appStore.nowPlayingTab === tab.id}
                    role="tab"
                    aria-selected={appStore.nowPlayingTab === tab.id}
                    onclick={() => {
                        appStore.nowPlayingTab = tab.id;
                    }}
                >
                    {tab.label}
                </button>
            {/each}
        </div>

        <!-- Mobile EQ & Queue quick actions (hidden on desktop) -->
        <div class="mobile-np-actions">
            <button
                class="mobile-np-icon"
                class:active={appStore.equalizer.enabled || appStore.eqModalOpen}
                aria-label="Equalizer"
                onclick={() => {
                    appStore.eqModalOpen = !appStore.eqModalOpen;
                }}
            >
                <SlidersVertical size={18} />
            </button>
            <button
                class="mobile-np-icon"
                class:active={appStore.queueDrawerOpen}
                aria-label="Playback Queue"
                onclick={() => {
                    appStore.queueDrawerOpen = !appStore.queueDrawerOpen;
                }}
            >
                <ListMusic size={19} />
            </button>
        </div>

        <div class="drag-region" data-tauri-drag-region></div>

        {#if !isAndroidUA}
            <div class="win-controls">
                <button
                    class="square-btn"
                    title="Compact Mini-Player"
                    aria-label="Switch to Mini-Player"
                    onclick={() => {
                        appStore.miniPlayerMode = true;
                    }}
                >
                    <Minimize2 size={15} />
                </button>
                <button
                    class="square-btn"
                    title="Minimize"
                    aria-label="Minimize window"
                    onclick={() => void minimizeWindow()}
                >
                    <Minus size={14} />
                </button>
                <button
                    class="square-btn"
                    title="Maximize / Restore"
                    aria-label="Maximize window"
                    onclick={() => void toggleMaximizeWindow()}
                >
                    <Square size={11} />
                </button>
                <button
                    class="square-btn close"
                    title="Close"
                    aria-label="Close window"
                    onclick={() => void closeWindow()}
                >
                    <X size={14} />
                </button>
            </div>
        {/if}
    </header>

    <!-- Main Now Playing stage + optional QueueDrawer -->
    <div class="np-workspace">
        <main
            class="np-stage"
            ontouchstart={onNpTouchStart}
            ontouchend={onNpTouchEnd}
        >
            {#if !track}
                <div class="nothing-playing">
                    <Disc3 size={64} strokeWidth={1.2} />
                    <h2>Nothing Playing</h2>
                    <p>Choose any track from your collection to enjoy the full Now Playing view.</p>
                    <button class="return-btn accent-transition" onclick={onBack}>
                        Browse Collection
                    </button>
                </div>
            {:else if appStore.nowPlayingTab === 'cover'}
                <!-- Sub-view 1: Dopamine Showcase (Cover) -->
                <div class="showcase-view">
                    <div class="showcase-inner">
                        <button
                            class="showcase-cover"
                            title="View full cover art"
                            onclick={() => {
                                if (backdropUrl) coverLightboxOpen = true;
                            }}
                        >
                            {#key track.id}
                                <div class="cover-fade-wrap dp-cover-crossfade">
                                    <CoverArt
                                        artworkId={track.artworkId}
                                        alt={track.albumTitle || track.title}
                                        rounded="md"
                                        shadow="lg"
                                    />
                                </div>
                            {/key}
                        </button>

                        <div class="showcase-meta">
                            <h1 class="sc-title">{track.title || track.fileName}</h1>
                            <div class="sc-artist">{formatTrackArtist(track)}</div>
                            <div class="sc-album">
                                {track.albumTitle || 'Unknown Album'}
                                {#if track.year > 0}
                                    <span> · {track.year}</span>
                                {/if}
                            </div>

                            <div class="sc-actions">
                                <div class="sc-rating" role="group" aria-label="Track rating">
                                    {#each [1, 2, 3, 4, 5] as star (star)}
                                        <button
                                            class="star-btn"
                                            aria-label={`Rate ${star} of 5 stars`}
                                            onclick={(e) => rateTrack(e, star)}
                                        >
                                            <Star size={19} />
                                            <span
                                                class="star-full"
                                                style="width:{starFill(star)}%"
                                                aria-hidden="true"
                                            >
                                                <Star size={19} fill="currentColor" />
                                            </span>
                                        </button>
                                    {/each}
                                </div>
                                <button
                                    class="love-pill"
                                    class:loved={track.love === 1}
                                    onclick={() => void appStore.toggleTrackLove(track)}
                                >
                                    <Heart
                                        size={15}
                                        fill={track.love === 1 ? 'currentColor' : 'none'}
                                    />
                                    <span>{track.love === 1 ? 'Loved' : 'Love'}</span>
                                </button>
                            </div>
                        </div>
                    </div>
                </div>
            {:else if appStore.nowPlayingTab === 'lyrics'}
                <!-- Sub-view 2: Synced Lyrics (Dopamine + Deezer 2-column style) -->
                <div class="lyrics-split">
                    <div class="lyrics-left">
                        <div class="lyrics-cover">
                            {#key track.id}
                                <div class="cover-fade-wrap dp-cover-crossfade">
                                    <CoverArt
                                        artworkId={track.artworkId}
                                        alt={track.albumTitle || track.title}
                                        rounded="md"
                                        shadow="lg"
                                    />
                                </div>
                            {/key}
                        </div>
                        <div class="source-badge">{lyricsSourceLabel}</div>
                        <h2 class="lyrics-title">{track.title || track.fileName}</h2>
                        <div class="lyrics-artist">{formatTrackArtist(track)}</div>
                    </div>

                    <div class="lyrics-right">
                        <SyncedLyrics
                            lyrics={appStore.lyrics}
                            loading={appStore.lyricsLoading}
                            positionMs={appStore.playback.positionMs}
                            onSeek={(ms) => void appStore.seek(ms)}
                            onRefresh={() => void appStore.fetchLyricsForTrack(track, true)}
                        />
                    </div>
                </div>
            {:else if appStore.nowPlayingTab === 'artist'}
                <!-- Sub-view 3: Artist Info (Dopamine 2-column style) -->
                <div class="artist-panel-wrap">
                    <ArtistInfoPanel
                        artistName={primaryArtist}
                        artistInfo={appStore.artistInfo}
                        loading={appStore.artistInfoLoading}
                        localAlbumCount={localArtistStats.albumCount}
                        localTrackCount={localArtistStats.trackCount}
                        onRefresh={() => {
                            if (primaryArtist) void appStore.fetchArtistInfo(primaryArtist, true);
                        }}
                    />
                </div>
            {:else}
                <!-- Sub-view 4: Real-Time FFT Visualizer -->
                <div class="visualizer-stage">
                    <div class="viz-caption">
                        <div class="viz-title truncate">{track.title || track.fileName}</div>
                        <div class="viz-artist truncate">{formatTrackArtist(track)}</div>
                    </div>
                    <div class="viz-canvas-wrap">
                        <VisualizerCanvas
                            active={appStore.nowPlayingTab === 'visualizer'}
                            {isPlaying}
                        />
                    </div>
                </div>
            {/if}
        </main>

        <QueueDrawer />
    </div>

    <!-- Translucent minimalist bottom bar with flush wavy progress bar + 4 sub-view icons -->
    <PlaybackBar mode="now-playing" />

    <!-- Optional full-size cover art lightbox -->
    {#if coverLightboxOpen && backdropUrl}
        <div
            class="lightbox"
            role="dialog"
            aria-modal="true"
            aria-label="Cover art preview"
            tabindex="-1"
            onclick={() => {
                coverLightboxOpen = false;
            }}
            onkeydown={(e) => {
                if (e.key === 'Escape') coverLightboxOpen = false;
            }}
        >
            <img src={backdropUrl} alt={track?.albumTitle || 'Cover art'} draggable="false" />
        </div>
    {/if}
</div>

<style>
    .now-playing-shell {
        position: relative;
        width: 100%;
        height: 100%;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        background: var(--bg-primary);
    }

    /* Full-screen blurred album art backdrop */
    .backdrop-layer {
        position: absolute;
        inset: 0;
        z-index: 0;
        overflow: hidden;
        pointer-events: none;
    }

    .backdrop-img {
        position: absolute;
        inset: -64px;
        background-position: center;
        background-size: cover;
        background-repeat: no-repeat;
        filter: blur(56px) brightness(0.54) saturate(1.32);
        transform: scale(1.1);
        transition:
            background-image 520ms ease,
            filter 260ms ease;
    }

    .backdrop-img.light {
        filter: blur(56px) brightness(1.06) saturate(1.22);
        opacity: 0.24;
    }

    .backdrop-fallback {
        position: absolute;
        inset: 0;
        background: radial-gradient(
            circle at 30% 30%,
            var(--accent-color-muted),
            var(--bg-primary) 72%
        );
    }

    .backdrop-ambient {
        position: absolute;
        inset: 0;
        background:
            radial-gradient(ellipse 65% 58% at 22% 28%, var(--accent-color-muted) 0%, transparent 72%),
            radial-gradient(ellipse 58% 60% at 80% 75%, var(--accent-soft) 0%, transparent 70%),
            var(--bg-primary);
    }

    .backdrop-solid {
        position: absolute;
        inset: 0;
        background: var(--bg-primary);
    }

    .cover-fade-wrap {
        width: 100%;
        height: 100%;
    }

    .backdrop-scrim {
        position: absolute;
        inset: 0;
        background:
            radial-gradient(
                ellipse 75% 65% at 50% 44%,
                var(--scrim-radial-center) 0%,
                var(--scrim-radial-edge) 100%
            ),
            linear-gradient(
                180deg,
                var(--scrim-top) 0%,
                var(--scrim-mid) 46%,
                var(--scrim-bot) 100%
            );
    }

    /* Floating top bar */
    .np-topbar {
        position: relative;
        z-index: 20;
        height: var(--titlebar-height);
        display: flex;
        align-items: stretch;
        flex-shrink: 0;
        transition:
            opacity 900ms var(--ease-out-soft),
            visibility 0s 900ms;
    }

    .now-playing-shell :global(footer.playback-pane) {
        transition: opacity 700ms var(--ease-out-soft);
    }

    .chrome-idle .np-topbar {
        opacity: 0;
        visibility: hidden;
        pointer-events: none;
    }

    .chrome-idle :global(footer.playback-pane) {
        opacity: 0;
        pointer-events: none;
    }

    .drag-region {
        flex: 1;
    }

    .win-controls {
        display: flex;
        align-items: stretch;
    }

    .square-btn {
        width: 46px;
        height: var(--titlebar-height);
        display: grid;
        place-items: center;
        color: var(--text-primary);
        opacity: 0.82;
    }

    .square-btn:hover {
        opacity: 1;
        background: var(--accent-color);
        color: var(--color-on-accent);
    }

    .square-btn.close:hover {
        background: var(--color-danger);
        color: var(--color-on-danger);
    }

    .np-workspace {
        position: relative;
        z-index: 10;
        flex: 1;
        min-height: 0;
        display: flex;
        overflow: hidden;
    }

    .np-stage {
        flex: 1;
        min-width: 0;
        height: 100%;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        touch-action: pan-y;
    }

    /* Every panel swap arrives, so the phone never feels static. */
    .showcase-view,
    .lyrics-split,
    .visualizer-stage,
    .artist-panel-wrap {
        animation: dp-view-enter 260ms var(--ease-out-quart) both;
    }

    .artist-panel-wrap {
        flex: 1;
        min-height: 0;
        height: 100%;
        display: flex;
        flex-direction: column;
    }

    /* Nothing playing */
    .nothing-playing {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 12px;
        text-align: center;
        color: var(--text-secondary);
        padding: 32px;
    }

    .nothing-playing h2 {
        font-size: 24px;
        font-weight: 300;
        letter-spacing: -0.015em;
        color: var(--text-primary);
    }

    .return-btn {
        margin-top: 6px;
        padding: 8px 18px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 13px;
        font-weight: 500;
    }

    .return-btn:hover {
        background: var(--accent-color-hover);
    }

    /* Sub-view 1: Showcase */
    .showcase-view {
        flex: 1;
        display: flex;
        align-items: center;
        justify-content: center;
        padding: clamp(32px, 6vw, 96px);
        overflow: hidden;
    }

    .showcase-inner {
        display: flex;
        align-items: flex-end;
        gap: clamp(28px, 4vw, 52px);
        max-width: 1020px;
        width: 100%;
    }

    .showcase-cover {
        --cover-size: clamp(220px, min(32vw, 52vh), 372px);
        width: var(--cover-size);
        height: var(--cover-size);
        flex-shrink: 0;
        cursor: zoom-in;
        /* Legacy Dopamine cover reflection */
        -webkit-box-reflect: below 8px
            linear-gradient(transparent 72%, rgba(255, 255, 255, 0.14));
    }

    .showcase-cover:hover {
        transform: scale(1.015);
    }

    .showcase-meta {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding-bottom: 8px;
    }

    .sc-title {
        font-size: clamp(28px, 3.6vw, 44px);
        font-weight: 300;
        letter-spacing: -0.025em;
        line-height: 1.14;
        color: var(--text-primary);
    }

    .sc-artist {
        font-size: clamp(17px, 1.9vw, 23px);
        font-weight: 400;
        color: var(--text-secondary);
    }

    .sc-album {
        font-size: 14px;
        font-weight: 400;
        color: var(--text-muted);
    }

    .sc-actions {
        margin-top: 10px;
        display: flex;
        align-items: center;
        gap: 16px;
    }

    .sc-rating {
        display: flex;
        align-items: center;
        gap: 1px;
    }

    .star-btn {
        position: relative;
        width: 24px;
        height: 24px;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0.72;
        transition:
            transform 260ms var(--spring),
            opacity 160ms var(--ease-out-quart);
    }

    .star-btn:hover {
        opacity: 1;
        transform: translateY(-1px) scale(1.1);
    }

    .star-btn:active {
        transform: scale(0.86);
    }

    .star-btn :global(svg) {
        pointer-events: none;
    }

    .star-full {
        position: absolute;
        left: 0;
        top: 0;
        height: 100%;
        overflow: hidden;
        color: var(--accent-text);
        pointer-events: none;
    }

    .star-full :global(svg) {
        display: block;
    }

    .love-pill {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 6px 14px;
        border-radius: 999px;
        background: var(--bg-hover);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
        font-size: 12.5px;
        font-weight: 500;
    }

    .love-pill:hover {
        color: var(--text-primary);
        border-color: var(--border-strong);
    }

    .love-pill.loved {
        color: var(--color-love);
        border-color: var(--color-love-border);
        background: var(--color-love-bg);
    }

    /* Sub-view 2: Synced Lyrics (2-column) */
    .lyrics-split {
        flex: 1;
        min-height: 0;
        display: flex;
        flex-direction: row;
        gap: clamp(32px, 4.5vw, 56px);
        padding: clamp(28px, 5vw, 72px) clamp(32px, 6vw, 96px) 24px;
        max-width: 1220px;
        width: 100%;
        margin: 0 auto;
    }

    .lyrics-left {
        --lcover-size: clamp(180px, min(24vw, 38vh), 288px);
        flex: 0 0 var(--lcover-size);
        width: var(--lcover-size);
        display: flex;
        flex-direction: column;
        justify-content: center;
        gap: 10px;
    }

    .lyrics-cover {
        width: var(--lcover-size);
        height: var(--lcover-size);
    }

    .source-badge {
        display: inline-flex;
        align-self: flex-start;
        font-size: 11px;
        font-weight: 500;
        letter-spacing: 0.01em;
        color: var(--accent-text);
        background: var(--accent-soft);
        padding: 3px 10px;
        border-radius: 999px;
        margin-top: 4px;
    }

    .lyrics-title {
        font-size: 22px;
        font-weight: 300;
        letter-spacing: -0.02em;
        line-height: 1.24;
    }

    .lyrics-artist {
        font-size: 14px;
        color: var(--text-secondary);
    }

    .lyrics-right {
        flex: 1;
        min-width: 0;
        height: 100%;
        overflow: hidden;
    }

    /* Sub-view 4: Visualizer */
    .visualizer-stage {
        flex: 1;
        min-height: 0;
        display: flex;
        flex-direction: column;
        padding: 24px clamp(32px, 6vw, 72px) 16px;
    }

    .viz-caption {
        text-align: center;
        margin-bottom: 12px;
    }

    .viz-title {
        font-size: 24px;
        font-weight: 300;
        letter-spacing: -0.02em;
    }

    .viz-artist {
        font-size: 14px;
        color: var(--text-secondary);
    }

    .viz-canvas-wrap {
        flex: 1;
        min-height: 0;
    }

    /* Full-cover lightbox */
    .lightbox {
        position: fixed;
        inset: 0;
        z-index: 100;
        background: var(--lightbox-bg);
        display: grid;
        place-items: center;
        cursor: zoom-out;
        padding: 40px;
    }

    .lightbox img {
        max-width: min(86vw, 680px);
        max-height: 82vh;
        border-radius: 12px;
        object-fit: contain;
        box-shadow: 0 20px 60px rgba(0, 0, 0, 0.65);
    }

    .mobile-np-pills,
    .mobile-np-actions {
        display: none;
    }

    @media (max-width: 820px) {
        .showcase-view {
            padding: 24px 28px;
        }
        .showcase-inner {
            gap: 24px;
        }
        .lyrics-split {
            padding: 20px 28px;
            gap: 24px;
        }
    }

    @media (max-width: 768px) {
        .np-topbar {
            height: calc(54px + var(--safe-top));
            padding: var(--safe-top) 6px 0 4px;
            align-items: center;
            gap: 4px;
        }

        .square-btn.back-btn {
            width: 44px;
            height: 44px;
            border-radius: 50%;
            opacity: 0.95;
            flex-shrink: 0;
        }

        .drag-region,
        .win-controls {
            display: none;
        }

        .mobile-np-pills {
            display: flex;
            align-items: center;
            gap: 2px;
            flex: 1;
            min-width: 0;
            justify-content: center;
            overflow-x: auto;
            scrollbar-width: none;
            padding: 3px;
            border-radius: 999px;
            background: color-mix(in oklab, var(--bg-elevated) 68%, transparent);
            border: 1px solid var(--border-subtle);
        }

        .mobile-np-pills::-webkit-scrollbar {
            display: none;
        }

        .np-pill {
            min-height: 32px;
            padding: 0 9px;
            border-radius: 999px;
            font-size: 11.5px;
            font-weight: 500;
            color: var(--text-secondary);
            white-space: nowrap;
            flex-shrink: 0;
            transition:
                background-color 180ms var(--ease-out-quart),
                color 180ms var(--ease-out-quart),
                transform 300ms var(--spring);
        }

        .np-pill:active {
            transform: scale(0.92);
        }

        .np-pill.active {
            background: var(--accent-color);
            color: var(--color-on-accent);
            transform: translateY(-1px);
        }

        .mobile-np-actions {
            display: flex;
            align-items: center;
            flex-shrink: 0;
        }

        .mobile-np-icon {
            width: 42px;
            height: 42px;
            border-radius: 50%;
            display: grid;
            place-items: center;
            color: var(--text-primary);
            opacity: 0.88;
        }

        .mobile-np-icon.active {
            color: var(--accent-text);
            opacity: 1;
        }

        /* Vertical Showcase stack */
        .showcase-view {
            padding: 12px 22px 16px;
            align-items: center;
        }

        .showcase-inner {
            flex-direction: column;
            align-items: center;
            gap: 20px;
            text-align: center;
        }

        .showcase-cover {
            --cover-size: min(76vw, 44vh, 340px);
        }

        .showcase-meta {
            width: 100%;
            align-items: center;
            padding-bottom: 0;
            gap: 5px;
        }

        .sc-title {
            font-size: clamp(21px, 5.5vw, 28px);
            font-weight: 400;
        }

        .sc-artist {
            font-size: 15.5px;
        }

        .sc-album {
            font-size: 13px;
        }

        .sc-actions {
            margin-top: 8px;
            justify-content: center;
        }

        .love-pill {
            min-height: 38px;
            padding: 6px 16px;
        }

        /* Full-height Synced Lyrics on mobile */
        .lyrics-split {
            flex-direction: column;
            padding: 8px 6px 8px;
            gap: 0;
        }

        .lyrics-left {
            display: none;
        }

        .lyrics-right {
            flex: 1;
            min-height: 0;
        }

        /* Visualizer stage on mobile */
        .visualizer-stage {
            padding: 12px 16px 8px;
        }

        .viz-title {
            font-size: 19px;
        }
    }
</style>
