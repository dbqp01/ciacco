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
    import { MediaQuery } from 'svelte/reactivity';
    import {
        closeWindow,
        formatDuration,
        formatTrackArtist,
        minimizeWindow,
        resolveArtworkUrl,
        toggleMaximizeWindow,
    } from '../api';
    import ArtistInfoPanel from '../components/ArtistInfoPanel.svelte';
    import CoverArt from '../components/CoverArt.svelte';
    import PlaybackBar from '../components/PlaybackBar.svelte';
    import PlayingBars from '../components/PlayingBars.svelte';
    import QueueDrawer from '../components/QueueDrawer.svelte';
    import SyncedLyrics from '../components/SyncedLyrics.svelte';
    import { isAndroidUA } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { NowPlayingTab } from '../types';

    type Section = 'cover' | 'lyrics' | 'artist';
    type PaneTab = 'lyrics' | 'artist' | 'queue';

    // Narrow: one scrolling column (cover, transport, lyrics, artist). Wide: player left, tabbed pane right.
    const mobileTabs: { id: Section; label: string }[] = [
        { id: 'cover', label: 'Player' },
        { id: 'lyrics', label: 'Lyrics' },
        { id: 'artist', label: 'Artist' },
    ];
    const paneTabs: { id: PaneTab; label: string }[] = [
        { id: 'lyrics', label: 'Lyrics' },
        { id: 'artist', label: 'Artist' },
        { id: 'queue', label: 'Up next' },
    ];
    // shortcut: Up next renders at most 50 rows unvirtualized, the full list lives in QueueDrawer.
    const UP_NEXT_LIMIT = 50;

    interface Props {
        onBack: () => void;
    }

    let { onBack }: Props = $props();

    const wide = new MediaQuery('(min-width: 900px)');
    const reduceMotion = new MediaQuery('(prefers-reduced-motion: reduce)');

    let coverLightboxOpen = $state(false);

    // Idle immersion: only the window controls retreat; tabs and transport always stay.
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

    let track = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);
    let primaryArtist = $derived(track ? track.artists[0] ?? track.albumArtists[0] ?? '' : '');
    let backdropUrl = $derived(resolveArtworkUrl(track?.artworkId));

    // The visualizer view is gone; the value is still accepted and shows the player.
    let currentTab = $derived<Section>(
        appStore.nowPlayingTab === 'visualizer' ? 'cover' : appStore.nowPlayingTab,
    );
    let upNext = $state(false);
    let paneTab = $derived<PaneTab>(upNext ? 'queue' : currentTab === 'artist' ? 'artist' : 'lyrics');

    $effect(() => {
        void appStore.nowPlayingTab;
        upNext = false;
    });

    // Narrow layout: tabs scroll to sections; the indicator follows what is on screen.
    let stageEl = $state<HTMLElement | null>(null);
    let sectionEls = $state<Partial<Record<Section, HTMLElement>>>({});
    let seen = $state<Section>('cover');

    function scrollToSection(id: Section, smooth = true) {
        sectionEls[id]?.scrollIntoView({
            block: 'start',
            behavior: smooth && !reduceMotion.current ? 'smooth' : 'auto',
        });
    }

    let firstScroll = true;
    $effect(() => {
        if (wide.current) return;
        scrollToSection(currentTab, !firstScroll);
        firstScroll = false;
    });

    function onStageScroll() {
        if (wide.current || !stageEl) return;
        const line = stageEl.scrollTop + stageEl.clientHeight * 0.35;
        let next: Section = 'cover';
        for (const id of ['lyrics', 'artist'] as const) {
            const el = sectionEls[id];
            if (el && el.offsetTop <= line) next = id;
        }
        seen = next;
    }

    function selectSection(id: NowPlayingTab) {
        appStore.nowPlayingTab = id;
        upNext = false;
        if (!wide.current && id !== 'visualizer') scrollToSection(id);
    }

    function selectPane(id: PaneTab) {
        if (id === 'queue') upNext = true;
        else selectSection(id);
    }

    // Swipe left/right steps through the tabs of the current layout.
    let touchX = 0;
    let touchY = 0;

    let swipeIgnored = false;

    function onNpTouchStart(event: TouchEvent) {
        const touch = event.touches[0];
        if (!touch) return;
        // Dragging the seek bar or volume must never also flip tabs.
        swipeIgnored = !!(event.target as Element | null)?.closest('[role="slider"], input');
        touchX = touch.clientX;
        touchY = touch.clientY;
    }

    function onNpTouchEnd(event: TouchEvent) {
        const touch = event.changedTouches[0];
        if (!touch) return;
        const dx = touch.clientX - touchX;
        const dy = touch.clientY - touchY;
        // Narrow layout is one vertical scroll: a sideways swipe jumping sections felt like a mis-tap.
        if (swipeIgnored || !wide.current) return;
        if (Math.abs(dx) < 64 || Math.abs(dx) < Math.abs(dy) * 1.4) return;
        const step = dx < 0 ? 1 : -1;
        const idx = paneTabs.findIndex((t) => t.id === paneTab);
        const next = paneTabs[Math.max(0, Math.min(paneTabs.length - 1, idx + step))];
        if (next.id !== paneTab) selectPane(next.id);
    }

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

    let upNextStart = $derived((appStore.playback.queueIndex ?? -1) + 1);
    let upNextTracks = $derived(
        appStore.playback.queue.slice(upNextStart, upNextStart + UP_NEXT_LIMIT),
    );
</script>

{#snippet tabBar(
    tabs: { id: string; label: string }[],
    active: string,
    onSelect: (id: string) => void,
    label: string,
)}
    <div
        class="tabbar"
        role="tablist"
        aria-label={label}
        style="--n:{tabs.length}; --i:{Math.max(0, tabs.findIndex((t) => t.id === active))}"
    >
        {#each tabs as tab (tab.id)}
            <button
                class="tab"
                class:active={active === tab.id}
                role="tab"
                aria-selected={active === tab.id}
                onclick={() => onSelect(tab.id)}
            >
                {tab.label}
            </button>
        {/each}
        <span class="tab-indicator" aria-hidden="true"></span>
    </div>
{/snippet}

{#snippet lyricsBlock()}
    {#if track}
        <SyncedLyrics
            lyrics={appStore.lyrics}
            loading={appStore.lyricsLoading}
            positionMs={appStore.playback.positionMs}
            onSeek={(ms) => void appStore.seek(ms)}
            onRefresh={() => void appStore.fetchLyricsForTrack(track, true)}
        />
    {/if}
{/snippet}

{#snippet artistBlock()}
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
{/snippet}

<div
    class="now-playing-shell dp-np-enter"
    class:chrome-idle={chromeIdle}
    class:wide={wide.current}
    class:playing={isPlaying}
>
    <!-- Backdrop modes: blurred cover (a tiny blurred tile scaled up), ambient gradient, minimal solid -->
    <div class="backdrop-layer" aria-hidden="true">
        {#if appStore.nowPlayingBackdrop === 'blurred'}
            <div class="backdrop-base"></div>
            {#if backdropUrl}
                <div
                    class="backdrop-tile"
                    class:light={appStore.effectiveTheme === 'light'}
                    style={`background-image: url("${backdropUrl.replace(/"/g, '\\"')}")`}
                ></div>
            {/if}
            <div class="backdrop-scrim"></div>
        {:else if appStore.nowPlayingBackdrop === 'gradient'}
            <div class="backdrop-ambient"></div>
        {:else}
            <div class="backdrop-solid"></div>
        {/if}
    </div>

    <header class="np-topbar" class:android-ua={isAndroidUA}>
        <button
            class="square-btn back-btn"
            title="Back to Collection (Esc)"
            aria-label="Back to Collection"
            onclick={onBack}
        >
            <ArrowLeft size={18} />
        </button>

        {#if !wide.current && track}
            <div class="mobile-tabs">
                {@render tabBar(mobileTabs, seen, (id) => selectSection(id as Section), 'Now Playing sections')}
            </div>
        {/if}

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

    <div class="np-workspace">
        <main
            class="np-stage"
            bind:this={stageEl}
            onscroll={onStageScroll}
            ontouchstart={onNpTouchStart}
            ontouchend={onNpTouchEnd}
        >
            {#if !track}
                <div class="nothing-playing">
                    <Disc3 size={64} strokeWidth={1.2} />
                    <h2>Nothing playing</h2>
                    <p>Choose any track from your collection to enjoy the full Now Playing view.</p>
                    <button class="return-btn accent-transition" onclick={onBack}>
                        Browse Collection
                    </button>
                </div>
            {:else}
                <section class="np-hero" bind:this={sectionEls.cover}>
                    <div class="hero-inner">
                        <div class="cover-stage">
                            <div class="cover-glow" aria-hidden="true"></div>
                            <button
                                class="hero-cover"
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
                        </div>

                        <div class="hero-meta">
                            <h1 class="sc-title">{track.title || track.fileName}</h1>
                            <div class="sc-artist-row">
                                <PlayingBars paused={!isPlaying} size="md" />
                                <span class="sc-artist">{formatTrackArtist(track)}</span>
                            </div>
                            <div class="sc-album">
                                <span>{track.albumTitle || 'Unknown Album'}</span>
                                {#if track.year > 0}
                                    <span class="tabular-num">{track.year}</span>
                                {/if}
                            </div>
                        </div>

                        <div class="sc-actions">
                            <div class="sc-rating" role="group" aria-label="Track rating">
                                {#each [1, 2, 3, 4, 5] as star (star)}
                                    <button
                                        class="star-btn"
                                        aria-label={`Rate ${star} of 5 stars`}
                                        onclick={(e) => rateTrack(e, star)}
                                    >
                                        <span class="star-glyph">
                                            <Star size={19} />
                                            <span
                                                class="star-full"
                                                style="width:{starFill(star)}%"
                                                aria-hidden="true"
                                            >
                                                <Star size={19} fill="currentColor" />
                                            </span>
                                        </span>
                                    </button>
                                {/each}
                            </div>
                            <button
                                class="love-pill"
                                class:loved={track.love === 1}
                                aria-pressed={track.love === 1}
                                onclick={() => void appStore.toggleTrackLove(track)}
                            >
                                <Heart
                                    size={15}
                                    fill={track.love === 1 ? 'currentColor' : 'none'}
                                />
                                <span>{track.love === 1 ? 'Loved' : 'Love'}</span>
                            </button>
                        </div>

                        <div class="np-transport">
                            <PlaybackBar mode="now-playing" />
                        </div>
                    </div>
                </section>

                {#if wide.current}
                    <aside class="np-pane">
                        <div class="pane-head">
                            {@render tabBar(paneTabs, paneTab, (id) => selectPane(id as PaneTab), 'Now Playing panels')}
                            {#if paneTab === 'lyrics'}
                                <span class="pane-note">{lyricsSourceLabel}</span>
                            {/if}
                        </div>
                        <div class="pane-body">
                            {#key paneTab}
                                <div class="pane-view">
                                    {#if paneTab === 'lyrics'}
                                        {@render lyricsBlock()}
                                    {:else if paneTab === 'artist'}
                                        {@render artistBlock()}
                                    {:else if upNextTracks.length === 0}
                                        <p class="up-next-empty">Nothing queued after this track.</p>
                                    {:else}
                                        <div class="up-next">
                                            {#each upNextTracks as t, j (`${t.id}-${upNextStart + j}`)}
                                                <button
                                                    class="up-row"
                                                    onclick={() =>
                                                        void appStore.playFromQueue(upNextStart + j)}
                                                    oncontextmenu={(e) =>
                                                        appStore.openTrackContextMenu(
                                                            e,
                                                            t,
                                                            appStore.playback.queue,
                                                        )}
                                                >
                                                    <CoverArt
                                                        artworkId={t.artworkId}
                                                        size={40}
                                                        rounded="sm"
                                                    />
                                                    <span class="up-meta">
                                                        <span class="up-title truncate">
                                                            {t.title || t.fileName}
                                                        </span>
                                                        <span class="up-artist truncate">
                                                            {formatTrackArtist(t)}
                                                        </span>
                                                    </span>
                                                    <span class="up-dur tabular-num">
                                                        {formatDuration(t.durationMs)}
                                                    </span>
                                                </button>
                                            {/each}
                                        </div>
                                    {/if}
                                </div>
                            {/key}
                        </div>
                    </aside>
                {:else}
                    <section class="np-section" bind:this={sectionEls.lyrics}>
                        <div class="section-head">
                            <h2>Lyrics</h2>
                            <span class="pane-note">{lyricsSourceLabel}</span>
                        </div>
                        <div class="lyrics-box">{@render lyricsBlock()}</div>
                    </section>
                    <section class="np-section" bind:this={sectionEls.artist}>
                        <div class="section-head">
                            <h2>Artist</h2>
                        </div>
                        {@render artistBlock()}
                    </section>
                {/if}
            {/if}
        </main>

        <QueueDrawer />
    </div>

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

    /* Backdrop */
    .backdrop-layer {
        position: absolute;
        inset: 0;
        z-index: 0;
        overflow: hidden;
        pointer-events: none;
    }

    .backdrop-base {
        position: absolute;
        inset: 0;
        background: var(--ambient);
    }

    /* A 48px tile blurred then scaled: the blur runs on 2,304 pixels, not the whole window. */
    .backdrop-tile {
        position: absolute;
        left: 50%;
        top: 50%;
        width: 48px;
        height: 48px;
        margin: -24px 0 0 -24px;
        background-position: center;
        background-size: cover;
        filter: blur(3px) saturate(1.4) brightness(0.62);
        transform: scale(64);
        will-change: transform;
        transition: opacity 600ms var(--ease-out-soft);
    }

    .backdrop-tile.light {
        filter: blur(3px) saturate(1.2) brightness(1.08);
        opacity: 0.32;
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

    .backdrop-ambient {
        position: absolute;
        inset: 0;
        background:
            radial-gradient(ellipse 70% 60% at 18% 22%, var(--ambient-2) 0%, transparent 72%),
            radial-gradient(ellipse 60% 55% at 85% 80%, var(--accent-soft) 0%, transparent 70%),
            linear-gradient(180deg, var(--ambient) 0%, var(--bg-primary) 100%);
    }

    .backdrop-solid {
        position: absolute;
        inset: 0;
        background: var(--bg-primary);
    }

    /* Top bar */
    .np-topbar {
        position: relative;
        z-index: 20;
        height: var(--titlebar-height);
        display: flex;
        align-items: stretch;
        flex-shrink: 0;
    }

    .win-controls {
        display: flex;
        align-items: stretch;
        transition:
            opacity 900ms var(--ease-out-soft),
            visibility 0s 900ms;
    }

    .chrome-idle .win-controls {
        opacity: 0;
        visibility: hidden;
        pointer-events: none;
    }

    .drag-region {
        flex: 1;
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

    .mobile-np-actions {
        display: none;
    }

    .mobile-tabs {
        flex: 0 1 360px;
        min-width: 0;
        align-self: center;
    }

    /* Tabs: text labels over a sliding accent underline */
    .tabbar {
        position: relative;
        display: grid;
        grid-template-columns: repeat(var(--n), minmax(0, 1fr));
        min-width: 0;
    }

    .tab {
        min-height: 44px;
        padding: 0 14px;
        font-size: 15px;
        font-weight: 500;
        color: var(--text-secondary);
        white-space: nowrap;
        transition: color var(--dur-fast) var(--ease-out-quart);
    }

    .tab:hover {
        color: var(--text-primary);
    }

    .tab.active {
        color: var(--text-primary);
    }

    .tab-indicator {
        position: absolute;
        left: 0;
        bottom: 0;
        width: calc(100% / var(--n));
        height: 3px;
        display: flex;
        justify-content: center;
        pointer-events: none;
        transform: translateX(calc(var(--i) * 100%));
        transition: transform 320ms var(--ease-out-quart);
    }

    .tab-indicator::before {
        content: '';
        width: min(56px, 70%);
        height: 100%;
        border-radius: 3px;
        background: var(--accent-color);
    }

    /* Workspace */
    .np-workspace {
        position: relative;
        z-index: 10;
        flex: 1;
        min-height: 0;
        display: flex;
        overflow: hidden;
    }

    .np-stage {
        position: relative;
        flex: 1;
        min-width: 0;
        height: 100%;
        overflow-y: auto;
        overflow-x: hidden;
        touch-action: pan-y;
        scrollbar-width: none;
    }

    .np-stage::-webkit-scrollbar {
        display: none;
    }

    .wide .np-stage {
        display: grid;
        grid-template-columns: minmax(0, 1fr) minmax(0, 1.1fr);
        gap: clamp(32px, 4vw, 72px);
        padding: 4px clamp(28px, 4vw, 72px) 28px;
        overflow: hidden;
    }

    .nothing-playing {
        grid-column: 1 / -1;
        height: 100%;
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
        font-weight: 400;
        letter-spacing: -0.015em;
        color: var(--text-primary);
    }

    .return-btn {
        margin-top: 6px;
        min-height: 44px;
        padding: 0 20px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 13.5px;
        font-weight: 500;
    }

    .return-btn:hover {
        background: var(--accent-color-hover);
    }

    /* Hero: cover, meta, actions, transport */
    .np-hero {
        display: flex;
        justify-content: center;
        padding: 8px 20px 20px;
        scroll-margin-top: 0;
    }

    .wide .np-hero {
        align-items: center;
        padding: 0;
        min-height: 0;
        overflow-y: auto;
        scrollbar-width: none;
    }

    .hero-inner {
        --cover-size: min(84vw, 50vh, 400px);
        width: 100%;
        max-width: 440px;
        display: flex;
        flex-direction: column;
        gap: 14px;
    }

    .wide .hero-inner {
        --cover-size: clamp(240px, min(30vw, 44vh), 440px);
        width: max(var(--cover-size), 320px);
        max-width: none;
    }

    .cover-stage {
        position: relative;
        width: var(--cover-size);
        height: var(--cover-size);
        align-self: center;
        /* Room for the reflection below the cover */
        margin-bottom: calc(var(--cover-size) * 0.1);
    }

    /* Slow ambient glow: brighter and breathing while playing, settled when paused. */
    .cover-glow {
        position: absolute;
        inset: -16%;
        border-radius: 50%;
        background: radial-gradient(closest-side, var(--accent-color-muted), transparent);
        opacity: 0.35;
        transform: scale(0.9);
        transition:
            opacity 1200ms var(--ease-out-soft),
            transform 1200ms var(--ease-out-soft);
        pointer-events: none;
    }

    .playing .cover-glow {
        opacity: 1;
        transform: scale(1);
        animation: np-breathe 7s ease-in-out 1200ms infinite alternate;
    }

    @keyframes np-breathe {
        from {
            transform: scale(1);
        }
        to {
            transform: scale(1.07);
        }
    }

    .hero-cover {
        position: relative;
        width: 100%;
        height: 100%;
        display: block;
        cursor: zoom-in;
        border-radius: var(--cover-radius-lg);
        transition: transform 420ms var(--spring);
        -webkit-box-reflect: below 6px
            linear-gradient(transparent 88%, color-mix(in oklab, var(--text-primary) 14%, transparent));
    }

    .hero-cover:hover {
        transform: scale(1.015);
    }

    .cover-fade-wrap {
        width: 100%;
        height: 100%;
    }

    .hero-meta {
        display: flex;
        flex-direction: column;
        gap: 4px;
        min-width: 0;
    }

    .sc-title {
        font-size: 24px;
        font-weight: 600;
        letter-spacing: -0.02em;
        line-height: 1.2;
        color: var(--text-primary);
        overflow-wrap: break-word;
        min-width: 0;
    }

    .wide .sc-title {
        font-size: 32px;
    }

    .sc-artist-row {
        display: flex;
        align-items: center;
        gap: 10px;
        min-width: 0;
    }

    .sc-artist {
        font-size: 17px;
        color: var(--text-primary);
        opacity: 0.86;
        min-width: 0;
        overflow-wrap: break-word;
    }

    .sc-album {
        display: flex;
        flex-wrap: wrap;
        column-gap: 14px;
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    .sc-actions {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
    }

    .sc-rating {
        display: flex;
        align-items: center;
    }

    .star-btn {
        width: 32px;
        height: 32px;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        transition: transform 260ms var(--spring);
    }

    .star-btn:hover {
        transform: translateY(-1px) scale(1.1);
    }

    .star-btn:active {
        transform: scale(0.86);
    }

    .star-glyph {
        position: relative;
        display: block;
        width: 19px;
        height: 19px;
        pointer-events: none;
    }

    .star-glyph :global(svg) {
        display: block;
    }

    .star-full {
        position: absolute;
        left: 0;
        top: 0;
        height: 100%;
        overflow: hidden;
        color: var(--accent-text);
    }

    .love-pill {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        min-height: 36px;
        padding: 0 16px;
        border-radius: 999px;
        background: color-mix(in oklab, var(--bg-elevated) 60%, transparent);
        border: 1px solid var(--border-subtle);
        color: var(--text-primary);
        font-size: 13.5px;
        font-weight: 500;
        transition:
            background-color var(--dur-fast) var(--ease-out-quart),
            border-color var(--dur-fast) var(--ease-out-quart),
            color var(--dur-fast) var(--ease-out-quart);
    }

    .love-pill:hover {
        border-color: var(--border-strong);
    }

    .love-pill.loved {
        color: var(--color-love);
        border-color: var(--color-love-border);
        background: var(--color-love-bg);
    }

    /* PlaybackBar rendered inline as the transport block */
    .np-transport :global(footer.playback-pane) {
        height: auto;
        background: transparent;
        padding: 0;
        gap: 8px;
        z-index: auto;
    }

    .np-transport :global(footer.playback-pane .play-btn) {
        width: 64px;
        height: 64px;
        box-shadow: var(--shadow-md);
    }

    .np-transport :global(footer.playback-pane .play-btn svg) {
        width: 26px;
        height: 26px;
    }

    @media (min-width: 769px) {
        .now-playing-shell .np-transport :global(.mobile-np-times) {
            display: flex;
            justify-content: space-between;
            font-size: 12px;
            color: var(--text-secondary);
        }

        .now-playing-shell .np-transport :global(.controls-row) {
            display: flex;
            flex-direction: column;
            align-items: center;
            gap: 14px;
            padding: 0;
        }

        .now-playing-shell .np-transport :global(.zone-left),
        .now-playing-shell .np-transport :global(.time-readout) {
            display: none;
        }

        .now-playing-shell .np-transport :global(.zone-center) {
            width: 100%;
            max-width: 360px;
            justify-content: space-between;
        }

        .now-playing-shell .np-transport :global(.zone-center .ctrl-btn) {
            width: 44px;
            height: 44px;
        }

        .now-playing-shell .np-transport :global(.zone-right) {
            justify-content: center;
        }
    }

    /* Wide: right pane with persistent tabs */
    .np-pane {
        min-height: 0;
        display: flex;
        flex-direction: column;
        padding-left: clamp(20px, 2.5vw, 40px);
        border-left: 1px solid var(--border-subtle);
    }

    .pane-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        border-bottom: 1px solid var(--border-subtle);
        flex-shrink: 0;
    }

    .pane-head .tabbar {
        width: min(100%, 360px);
    }

    .pane-note {
        font-size: 12px;
        color: var(--text-secondary);
        white-space: nowrap;
    }

    .pane-body {
        flex: 1;
        min-height: 0;
        position: relative;
    }

    .pane-view {
        height: 100%;
        padding-top: 16px;
        animation: dp-view-enter 260ms var(--ease-out-quart) both;
    }

    .up-next {
        height: 100%;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 2px;
        padding-right: 4px;
    }

    .up-row {
        display: grid;
        grid-template-columns: 40px minmax(0, 1fr) auto;
        align-items: center;
        gap: 12px;
        padding: 6px 8px;
        border-radius: var(--radius-md);
        text-align: left;
        transition: background-color var(--dur-fast) var(--ease-out-quart);
    }

    .up-row:hover {
        background: var(--bg-hover);
    }

    .up-meta {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }

    .up-title {
        font-size: 13.5px;
        font-weight: 500;
        color: var(--text-primary);
    }

    .up-artist,
    .up-dur {
        font-size: 12px;
        color: var(--text-secondary);
    }

    .up-next-empty {
        padding-top: 24px;
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    /* Narrow: sections below the player */
    .np-section {
        padding: 12px 20px 28px;
        max-width: 640px;
        margin: 0 auto;
        scroll-margin-top: 0;
    }

    .np-section:last-child {
        padding-bottom: calc(32px + var(--safe-bottom));
    }

    .section-head {
        display: flex;
        align-items: baseline;
        justify-content: space-between;
        gap: 12px;
        padding-bottom: 10px;
        margin-bottom: 8px;
        border-bottom: 1px solid var(--border-subtle);
    }

    .section-head h2 {
        font-size: 20px;
        font-weight: 600;
        letter-spacing: -0.01em;
        color: var(--text-primary);
    }

    .lyrics-box {
        height: min(64vh, 520px);
    }

    /* Lightbox */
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
        border-radius: var(--radius-lg);
        object-fit: contain;
        box-shadow: var(--shadow-lg);
    }

    @media (max-width: 768px) {
        .np-topbar {
            height: calc(56px + var(--safe-top));
            padding: var(--safe-top) 4px 0;
            align-items: center;
            gap: 2px;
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

        .mobile-tabs {
            flex: 1;
        }

        .mobile-tabs .tab {
            padding: 0 6px;
        }

        .mobile-np-actions {
            display: flex;
            align-items: center;
            flex-shrink: 0;
            margin-left: auto;
        }

        .mobile-np-icon {
            width: 44px;
            height: 44px;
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

        .star-btn {
            width: 44px;
            height: 44px;
        }

        .love-pill {
            min-height: 44px;
        }
    }

    @media (max-width: 380px) {
        .star-btn {
            width: 38px;
        }
    }
</style>
