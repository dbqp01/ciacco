<script lang="ts">
    import {
        ArrowLeft,
        ChevronDown,
        Copy,
        Disc3,
        Heart,
        ListMusic,
        ListPlus,
        Minimize2,
        Minus,
        MoreHorizontal,
        SlidersHorizontal,
        Square,
        Star,
        Timer,
        X,
    } from 'lucide-svelte';
    import { onMount } from 'svelte';
    import { onDestroy } from 'svelte';
    import { quartOut } from 'svelte/easing';
    import { MediaQuery } from 'svelte/reactivity';
    import { fade } from 'svelte/transition';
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
    import BlurredArt from '../components/BlurredArt.svelte';
    import PlaybackBar from '../components/PlaybackBar.svelte';
    import PlayGlyph from '../components/PlayGlyph.svelte';
    import PlayingBars from '../components/PlayingBars.svelte';
    import QueueDrawer from '../components/QueueDrawer.svelte';
    import SyncedLyrics from '../components/SyncedLyrics.svelte';
    import { isAndroidUA } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { NowPlayingTab, Track } from '../types';

    type Section = 'cover' | 'lyrics' | 'artist';
    type PaneTab = 'lyrics' | 'artist' | 'queue';

    // Narrow: one scrolling column (cover, transport, up next, lyrics, artist). Wide: player left, tabbed pane right.
    const paneTabs: { id: PaneTab; label: string }[] = [
        { id: 'lyrics', label: 'Letra' },
        { id: 'queue', label: 'A continuación' },
        { id: 'artist', label: 'Artista' },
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
    let mobileMode = $state<'music' | 'lyrics'>(appStore.nowPlayingTab === 'lyrics' ? 'lyrics' : 'music');
    let moreSheetOpen = $state(false);
    let moreSubView = $state<'main' | 'timer'>('main');
    let morePlaylistsOpen = $state(false);
    let pendingTimerMode = $state<'minutes' | 'track'>('minutes');
    let pendingTimerMin = $state(20);
    let tapX = $state('50%');
    let tapY = $state('50%');
    // Focus the lightbox while it is open so it receives Escape itself; hand focus back on close.
    let coverBtnEl = $state<HTMLButtonElement | null>(null);
    // Container that carries --np-energy & 3-band energy vars; the only per-frame write in this view.
    let shellEl = $state<HTMLDivElement | null>(null);
    let lightboxEl = $state<HTMLDivElement | null>(null);
    let lightboxWasOpen = false;

    // Android hardware back closes the options sheet, lyrics mode, or cover lightbox before returning.
    const viewBack = (): boolean => {
        if (moreSheetOpen) {
            if (moreSubView === 'timer') {
                moreSubView = 'main';
            } else {
                moreSheetOpen = false;
            }
            return true;
        }
        if (!wide.current && mobileMode === 'lyrics') {
            mobileMode = 'music';
            return true;
        }
        if (!coverLightboxOpen) return false;
        coverLightboxOpen = false;
        return Boolean(backdropUrl);
    };
    appStore.registerViewBack(viewBack);
    onDestroy(() => appStore.clearViewBack(viewBack));

    function openMoreSheet() {
        moreSubView = 'main';
        morePlaylistsOpen = false;
        if (appStore.sleepTimerMode === 'track') {
            pendingTimerMode = 'track';
        } else if (appStore.sleepTimerMode !== 'off') {
            pendingTimerMode = 'minutes';
            const n = Number(appStore.sleepTimerMode);
            if (Number.isFinite(n) && n >= 5) pendingTimerMin = Math.min(120, Math.round(n));
        } else {
            pendingTimerMode = 'minutes';
        }
        moreSheetOpen = true;
    }

    function confirmSleepTimer() {
        if (pendingTimerMode === 'track') {
            appStore.setSleepTimer('track');
        } else {
            appStore.setSleepTimer(`${pendingTimerMin}`);
        }
        moreSheetOpen = false;
    }

    function onHeroCoverClick(e: MouseEvent) {
        if (!wide.current) {
            const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
            tapX = `${(((e.clientX - rect.left) / Math.max(1, rect.width)) * 100).toFixed(1)}%`;
            tapY = `${(((e.clientY - rect.top) / Math.max(1, rect.height)) * 100).toFixed(1)}%`;
            void appStore.togglePlayPause();
            return;
        }
        if (backdropUrl) coverLightboxOpen = true;
    }

    async function copyTrackInfo() {
        if (!track) return;
        const info = `${track.title || track.fileName} — ${formatTrackArtist(track)}${
            track.albumTitle ? ` (${track.albumTitle})` : ''
        }`;
        moreSheetOpen = false;
        try {
            await navigator.clipboard.writeText(info);
            appStore.showToast('Título y artista copiados');
        } catch {
            appStore.showToast('Portapapeles no disponible');
        }
    }

    $effect(() => {
        if (coverLightboxOpen) {
            lightboxEl?.focus();
        } else if (lightboxWasOpen) {
            coverBtnEl?.focus();
        }
        lightboxWasOpen = coverLightboxOpen;
    });

    // Idle immersion: only the window controls retreat; tabs and transport always stay.
    const IDLE_MS = 5000;
    let chromeIdle = $state(false);
    let idleTimer: ReturnType<typeof setTimeout> | null = null;

    function wakeChrome() {
        if (chromeIdle) chromeIdle = false;
        if (idleTimer) clearTimeout(idleTimer);
        idleTimer = setTimeout(() => {
            if (!appStore.queueDrawerOpen && !appStore.eqModalOpen && !coverLightboxOpen) {
                chromeIdle = true;
            }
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
        const half = event.detail > 0 && event.clientX < rect.left + rect.width / 2;
        const value = (star - 1) * 2 + (half ? 1 : 2);
        void appStore.setTrackRatingValue(track, value === appStore.trackRating(track) ? 0 : value);
    }

    function starFill(star: number): number {
        const rating = appStore.trackRating(track);
        if (rating >= star * 2) return 100;
        if (rating >= star * 2 - 1) return 50;
        return 0;
    }

    // "FLAC · 44.1 kHz · 900 kbps" — the technical detail an audiophile player owes.
    function audioQualityLabel(t: Track | null): string {
        if (!t) return '';
        const dot = t.fileName.lastIndexOf('.');
        const kind = dot >= 0 ? t.fileName.slice(dot + 1).toUpperCase() : '';
        const khz =
            t.sampleRate > 0
                ? `${(t.sampleRate / 1000).toFixed(t.sampleRate % 1000 === 0 ? 0 : 1)} kHz`
                : '';
        const kbps = t.bitRate > 0 ? `${Math.round(t.bitRate)} kbps` : '';
        return [kind, khz, kbps].filter(Boolean).join(' · ');
    }

    let track = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);

    // Captured once: a View Transition mount must not start the sheet entrance, or its
    // opacity 0 and translate are baked into the new-state screenshot.
    const enterAnimates = !appStore.viewTransitionActive;

    // Music energy: backend RMS & 3 frequency bands eased at 60fps into CSS vars on the shell.
    // Plain locals + direct DOM writes, so loudness never re-renders Svelte state.
    let energy = 0;
    let eLow = 0;
    let eMid = 0;
    let eHigh = 0;

    $effect(() => {
        const playing = isPlaying; // dependency: re-arm on play/pause transitions
        let lastWritten = -1;
        let lastTs = performance.now();
        let raf = 0;

        const easeBand = (cur: number, target: number, dt: number, attack: number, release: number) => {
            const tau = target > cur ? attack : release;
            let next = cur + (target - cur) * (1 - Math.exp(-dt / tau));
            if (Math.abs(target - next) < 0.002) next = target;
            return next;
        };

        const frame = (now: number) => {
            const dt = Math.min(64, now - lastTs); // clamp after stalls/tab switches
            lastTs = now;
            const target = playing ? Math.min(1, appStore.playback.level * 2.6) : 0;
            const tLow = playing ? Math.min(1, Math.pow(appStore.playback.levelLow * 3.8, 0.85)) : 0;
            const tMid = playing ? Math.min(1, Math.pow(appStore.playback.levelMid * 4.2, 0.85)) : 0;
            const tHigh = playing ? Math.min(1, Math.pow(appStore.playback.levelHigh * 5.2, 0.85)) : 0;

            if (reduceMotion.current) {
                energy = playing ? 0.55 : 0;
                eLow = playing ? 0.5 : 0;
                eMid = playing ? 0.45 : 0;
                eHigh = playing ? 0.4 : 0;
            } else {
                energy = easeBand(energy, target, dt, 100, 360);
                eLow = easeBand(eLow, tLow, dt, 55, 220);
                eMid = easeBand(eMid, tMid, dt, 65, 240);
                eHigh = easeBand(eHigh, tHigh, dt, 50, 200);
            }

            const sig = Math.round((energy + eLow + eMid + eHigh) * 500);
            if (shellEl && sig !== lastWritten) {
                lastWritten = sig;
                shellEl.style.setProperty('--np-energy', energy.toFixed(3));
                shellEl.style.setProperty('--e-low', eLow.toFixed(3));
                shellEl.style.setProperty('--e-mid', eMid.toFixed(3));
                shellEl.style.setProperty('--e-high', eHigh.toFixed(3));
            }
            if (playing || energy > 0 || eLow > 0 || eMid > 0 || eHigh > 0) {
                raf = requestAnimationFrame(frame);
            } else {
                raf = 0;
            }
        };

        raf = requestAnimationFrame(frame);
        return () => cancelAnimationFrame(raf);
    });
    let primaryArtist = $derived(track ? track.artists[0] ?? track.albumArtists[0] ?? '' : '');
    let artistNames = $derived(
        track ? (track.artists.length > 0 ? track.artists : track.albumArtists) : [],
    );
    let backdropUrl = $derived(resolveArtworkUrl(track?.artworkId));

    let currentTab = $derived<Section>(appStore.nowPlayingTab);
    let upNext = $state(false);
    let paneTab = $derived<PaneTab>(upNext ? 'queue' : currentTab === 'artist' ? 'artist' : 'lyrics');

    $effect(() => {
        void appStore.nowPlayingTab;
        upNext = false;
    });

    $effect(() => {
        if (wide.current) return;
        if (appStore.nowPlayingTab === 'lyrics') mobileMode = 'lyrics';
        else if (appStore.nowPlayingTab === 'cover') mobileMode = 'music';
    });

    function selectSection(id: NowPlayingTab) {
        appStore.nowPlayingTab = id;
        upNext = false;
        if (!wide.current) {
            mobileMode = id === 'lyrics' ? 'lyrics' : 'music';
        }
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
        if (!lyr || lyr.source === 'none') return 'Sin letra';
        if (lyr.source === 'embedded') return 'Letra incrustada';
        if (lyr.source === 'lrc') return 'Archivo .lrc local';
        return 'LRCLIB';
    });

    let upNextStart = $derived((appStore.playback.queueIndex ?? -1) + 1);
    let upNextTracks = $derived(
        appStore.playback.queue.slice(upNextStart, upNextStart + UP_NEXT_LIMIT),
    );
    let progressRatio = $derived(
        appStore.playback.durationMs > 0
            ? Math.max(0, Math.min(1, appStore.playback.positionMs / appStore.playback.durationMs))
            : 0,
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

{#snippet upRow(t: Track, index: number)}
    <button
        class="up-row"
        onclick={() => void appStore.playFromQueue(index)}
        oncontextmenu={(e) => appStore.openTrackContextMenu(e, t, appStore.playback.queue)}
    >
        <CoverArt artworkId={t.artworkId} size={40} rounded="sm" />
        <span class="up-meta">
            <span class="up-title truncate">{t.title || t.fileName}</span>
            <span class="up-artist truncate">{formatTrackArtist(t)}</span>
        </span>
        <span class="up-dur tabular-num">{formatDuration(t.durationMs)}</span>
    </button>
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
    class="now-playing-shell"
    class:dp-np-enter={enterAnimates}
    class:chrome-idle={chromeIdle}
    class:queue-open={appStore.queueDrawerOpen}
    class:wide={wide.current}
    bind:this={shellEl}
>
    <!-- Backdrop modes: blurred cover, ambient gradient, minimal solid + live 3-band reactive bloom -->
    <div class="backdrop-layer" aria-hidden="true">
        {#if appStore.nowPlayingBackdrop === 'blurred'}
            <div class="backdrop-base"></div>
            {#if backdropUrl}
                <BlurredArt src={backdropUrl} class="backdrop-tile {appStore.effectiveTheme === 'light' ? 'light' : ''}" />
            {/if}
            <div class="backdrop-scrim"></div>
        {:else if appStore.nowPlayingBackdrop === 'gradient'}
            <div class="backdrop-ambient"></div>
        {:else}
            <div class="backdrop-solid"></div>
        {/if}

        {#if appStore.nowPlayingBackdrop !== 'solid'}
            <div class="np-bloom-stage" class:live={isPlaying}>
                <span class="band-orb orb-low"></span>
                <span class="band-orb orb-mid"></span>
                <span class="band-orb orb-high"></span>
            </div>
        {/if}
    </div>

    <header class="np-topbar" class:android-ua={isAndroidUA}>
        <button
            class="square-btn back-btn"
            title="Volver (Esc)"
            aria-label="Volver"
            onclick={onBack}
        >
            {#if !wide.current}
                <ChevronDown size={22} />
            {:else}
                <ArrowLeft size={18} />
            {/if}
        </button>

        {#if !wide.current && track}
            <div class="mode-pill-wrap">
                <div class="mode-pill" data-mode={mobileMode} role="tablist" aria-label="Modo de vista">
                    <span class="mode-pill-thumb" aria-hidden="true"></span>
                    <button
                        class="mode-pill-btn"
                        class:active={mobileMode === 'music'}
                        role="tab"
                        aria-selected={mobileMode === 'music'}
                        onclick={() => (mobileMode = 'music')}
                    >
                        Música
                    </button>
                    <button
                        class="mode-pill-btn"
                        class:active={mobileMode === 'lyrics'}
                        role="tab"
                        aria-selected={mobileMode === 'lyrics'}
                        onclick={() => (mobileMode = 'lyrics')}
                    >
                        Letra
                    </button>
                </div>
            </div>
        {/if}

        <div class="drag-region" data-tauri-drag-region></div>

        {#if !wide.current && track}
            <button
                class="square-btn more-btn"
                aria-label="Más opciones"
                onclick={openMoreSheet}
            >
                <MoreHorizontal size={21} />
            </button>
        {/if}

        {#if !isAndroidUA}
            <div class="win-controls">
                <button
                    class="square-btn"
                    title="Minirreproductor"
                    aria-label="Cambiar al minirreproductor"
                    onclick={() => appStore.setMiniPlayerMode(true)}
                >
                    <Minimize2 size={15} />
                </button>
                <button
                    class="square-btn"
                    title="Minimizar"
                    aria-label="Minimizar ventana"
                    onclick={() => void minimizeWindow()}
                >
                    <Minus size={14} />
                </button>
                <button
                    class="square-btn"
                    title="Maximizar o restaurar"
                    aria-label="Maximizar ventana"
                    onclick={() => void toggleMaximizeWindow()}
                >
                    <Square size={11} />
                </button>
                <button
                    class="square-btn close"
                    title="Cerrar"
                    aria-label="Cerrar ventana"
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
            ontouchstart={onNpTouchStart}
            ontouchend={onNpTouchEnd}
        >
            {#if !track}
                <div class="nothing-playing">
                    <Disc3 size={64} strokeWidth={1.2} />
                    <h2>No se está reproduciendo nada</h2>
                    <p>Elige una canción de tu colección para verla aquí.</p>
                    <button class="return-btn accent-transition" onclick={onBack}>
                        Ir a la colección
                    </button>
                </div>
            {:else if !wide.current && mobileMode === 'lyrics'}
                <section class="mobile-lyrics-stage dp-view-enter">
                    <div class="ml-header">
                        <CoverArt
                            artworkId={track.artworkId}
                            alt={track.albumTitle || track.title}
                            size={38}
                            rounded="sm"
                        />
                        <div class="ml-meta">
                            <div class="ml-title truncate">{track.title || track.fileName}</div>
                            <div class="ml-sub truncate">
                                {formatTrackArtist(track)} · {lyricsSourceLabel}
                            </div>
                        </div>
                    </div>
                    <div class="ml-body">{@render lyricsBlock()}</div>
                    <div class="ml-footer">
                        <div class="ml-progress" aria-hidden="true">
                            <div class="ml-progress-fill" style="transform: scaleX({progressRatio});"></div>
                        </div>
                        <button
                            class="ml-play-btn accent-transition"
                            aria-label={isPlaying ? 'Pausar' : 'Reproducir'}
                            onclick={() => void appStore.togglePlayPause()}
                        >
                            <PlayGlyph playing={isPlaying} size={22} />
                        </button>
                    </div>
                </section>
            {:else}
                <section class="np-hero">
                    <div class="hero-inner">
                        <div class="cover-stage" class:paused={!isPlaying && !wide.current}>
                            <div class="cover-glow" aria-hidden="true"></div>
                            <button
                                class="hero-cover"
                                style="--tap-x: {tapX}; --tap-y: {tapY};"
                                title={wide.current ? 'Ver portada completa' : isPlaying ? 'Pausar' : 'Reproducir'}
                                aria-label={wide.current ? 'Ver portada completa' : isPlaying ? 'Pausar' : 'Reproducir'}
                                bind:this={coverBtnEl}
                                onclick={onHeroCoverClick}
                            >
                                {#key track.id}
                                    <div
                                        class="cover-fade-wrap"
                                        out:fade={appStore.viewTransitionActive ||
                                        reduceMotion.current
                                            ? { duration: 0 }
                                            : { duration: 200, easing: quartOut }}
                                    >
                                        <div
                                            class="cover-fade-layer"
                                            class:dp-cover-crossfade={!appStore.viewTransitionActive}
                                        >
                                            <CoverArt
                                                artworkId={track.artworkId}
                                                alt={track.albumTitle || track.title}
                                                rounded="md"
                                                shadow="lg"
                                            />
                                        </div>
                                    </div>
                                {/key}
                                {#if !wide.current}
                                    <span class="cover-wipe" aria-hidden="true">
                                        <span class="cover-wipe-pill">
                                            <PlayGlyph playing={false} size={28} />
                                        </span>
                                    </span>
                                {/if}
                            </button>
                            <div class="cover-reflection" aria-hidden="true">
                                {#if backdropUrl}
                                    <img src={backdropUrl} alt="" draggable="false" />
                                {/if}
                            </div>
                        </div>

                        <div class="hero-meta-row">
                            <div class="hero-meta">
                                <h1 class="sc-title" title={track.title || track.fileName}
                                    >{track.title || track.fileName}</h1
                                >
                                <div class="sc-artist-row">
                                    <PlayingBars paused={!isPlaying} size="md" energy />
                                    <span class="sc-artist">
                                        {#if artistNames.length > 0}
                                            {#each artistNames as name, i (name)}
                                                <button
                                                    class="np-link"
                                                    title={`Ir a ${name}`}
                                                    onclick={() => appStore.goToArtist(name)}
                                                    >{name}</button
                                                >{i < artistNames.length - 1 ? ', ' : ''}
                                            {/each}
                                        {:else}
                                            {formatTrackArtist(track)}
                                        {/if}
                                    </span>
                                </div>
                                <div class="sc-album">
                                    <button
                                        class="np-link"
                                        title="Ir al álbum"
                                        onclick={() => appStore.goToAlbum(track.albumKey)}
                                        >{track.albumTitle || 'Álbum desconocido'}</button
                                    >
                                    {#if track.year > 0}
                                        <span class="tabular-num">{track.year}</span>
                                    {/if}
                                    {#if audioQualityLabel(track)}
                                        <span class="sc-quality tabular-num">{audioQualityLabel(track)}</span>
                                    {/if}
                                </div>
                            </div>

                            {#if !wide.current}
                                <button
                                    class="love-btn mobile-inline-love"
                                    class:loved={appStore.trackLove(track) === 1}
                                    aria-label="Me gusta"
                                    title="Me gusta"
                                    aria-pressed={appStore.trackLove(track) === 1}
                                    onclick={() => void appStore.toggleTrackLove(track)}
                                >
                                    <Heart
                                        size={24}
                                        fill={appStore.trackLove(track) === 1 ? 'currentColor' : 'none'}
                                    />
                                </button>
                            {/if}
                        </div>

                        {#if wide.current}
                            <div class="sc-actions">
                                <div class="sc-rating" role="group" aria-label="Calificación">
                                    {#each [1, 2, 3, 4, 5] as star (star)}
                                        <button
                                            class="star-btn"
                                            aria-label={`Calificar con ${star} de 5 estrellas`}
                                            onclick={(e) => rateTrack(e, star)}
                                        >
                                            <span class="star-glyph">
                                                <Star size={18} />
                                                <span
                                                    class="star-full"
                                                    style="width:{starFill(star)}%"
                                                    aria-hidden="true"
                                                >
                                                    <Star size={18} fill="currentColor" />
                                                </span>
                                            </span>
                                        </button>
                                    {/each}
                                </div>
                                <button
                                    class="love-btn"
                                    class:loved={appStore.trackLove(track) === 1}
                                    aria-label="Me gusta"
                                    title="Me gusta"
                                    aria-pressed={appStore.trackLove(track) === 1}
                                    onclick={() => void appStore.toggleTrackLove(track)}
                                >
                                    <Heart
                                        size={22}
                                        fill={appStore.trackLove(track) === 1 ? 'currentColor' : 'none'}
                                    />
                                </button>
                            </div>
                        {/if}

                        <div class="np-transport">
                            <PlaybackBar mode="now-playing" />
                        </div>
                    </div>
                </section>

                {#if wide.current}
                    <aside class="np-pane">
                        <div class="pane-head">
                            {@render tabBar(paneTabs, paneTab, (id) => selectPane(id as PaneTab), 'Paneles de reproducción')}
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
                                        <p class="up-next-empty">No hay nada en cola después de esta canción.</p>
                                    {:else}
                                        <div class="up-next">
                                            {#each upNextTracks as t, j (`${t.id}-${upNextStart + j}`)}
                                                {@render upRow(t, upNextStart + j)}
                                            {/each}
                                        </div>
                                    {/if}
                                </div>
                            {/key}
                        </div>
                    </aside>
                {:else}
                    <section class="np-section artist-scroll-card">
                        <div class="section-head">
                            <h2>Acerca del artista</h2>
                        </div>
                        {@render artistBlock()}
                    </section>
                {/if}
            {/if}
        </main>

        {#if !wide.current && track}
            <div class="mobile-queue-bar">
                <button
                    class="mobile-queue-pill"
                    onclick={() => {
                        appStore.queueDrawerOpen = true;
                    }}
                >
                    <ListMusic size={17} />
                    <span>A continuación</span>
                    {#if upNextTracks.length > 0}
                        <span class="mq-count tabular-num">{upNextTracks.length}</span>
                    {/if}
                </button>
            </div>
        {/if}

        <QueueDrawer />
    </div>

    {#if moreSheetOpen && track}
        <div
            class="more-backdrop"
            role="presentation"
            onclick={() => {
                moreSheetOpen = false;
            }}
        >
            <div
                class="more-sheet"
                role="dialog"
                aria-modal="true"
                aria-label="Opciones de reproducción"
                tabindex="-1"
                onclick={(e) => e.stopPropagation()}
                onkeydown={(e) => {
                    if (e.key === 'Escape') moreSheetOpen = false;
                }}
            >
                {#if moreSubView === 'main'}
                    <div class="more-head">
                        <span>Opciones</span>
                        <button
                            class="more-close"
                            aria-label="Cerrar opciones"
                            onclick={() => {
                                moreSheetOpen = false;
                            }}
                        >
                            <X size={18} />
                        </button>
                    </div>

                    <button
                        class="more-row"
                        onclick={() => {
                            moreSheetOpen = false;
                            appStore.eqModalOpen = true;
                        }}
                    >
                        <span class="more-row-left"><SlidersHorizontal size={17} /><span>Ecualizador</span></span>
                        <span class="more-row-val">{appStore.equalizer.enabled ? appStore.equalizer.preset : 'Apagado'}</span>
                    </button>

                    <button
                        class="more-row"
                        onclick={() => {
                            moreSubView = 'timer';
                        }}
                    >
                        <span class="more-row-left"><Timer size={17} /><span>Temporizador</span></span>
                        <span class="more-row-val tabular-num">{appStore.sleepTimerBadge ?? 'Apagado'}</span>
                    </button>

                    <button
                        class="more-row"
                        onclick={() => {
                            morePlaylistsOpen = !morePlaylistsOpen;
                        }}
                    >
                        <span class="more-row-left"><ListPlus size={17} /><span>Guardar en playlist</span></span>
                        <span class="more-row-val tabular-num">{appStore.customPlaylists.length}</span>
                    </button>

                    {#if morePlaylistsOpen}
                        <div class="more-sublist">
                            {#if appStore.customPlaylists.length === 0}
                                <div class="more-empty">Todavía no hay playlists</div>
                            {:else}
                                {#each appStore.customPlaylists as pl (pl.id)}
                                    <button
                                        class="more-subrow truncate"
                                        onclick={() => {
                                            void appStore.addTrackToCustomPlaylist(pl.id, track.id);
                                            moreSheetOpen = false;
                                            appStore.showToast(`Guardada en "${pl.name}"`);
                                        }}
                                    >
                                        + {pl.name}
                                    </button>
                                {/each}
                            {/if}
                        </div>
                    {/if}

                    <button class="more-row" onclick={() => void copyTrackInfo()}>
                        <span class="more-row-left"><Copy size={17} /><span>Copiar título y artista</span></span>
                    </button>
                {:else}
                    <div class="more-head">
                        <button
                            class="more-back"
                            onclick={() => {
                                moreSubView = 'main';
                            }}
                        >
                            <ArrowLeft size={16} />
                            <span>Volver</span>
                        </button>
                        <span>Temporizador</span>
                        <span class="more-spacer"></span>
                    </div>

                    <div class="timer-display tabular-num">
                        {pendingTimerMode === 'track' ? 'Fin de canción' : `${pendingTimerMin} min`}
                    </div>

                    <div class="timer-slider-wrap">
                        <input
                            type="range"
                            min="5"
                            max="120"
                            step="5"
                            value={pendingTimerMin}
                            aria-label="Minutos del temporizador"
                            oninput={(e) => {
                                pendingTimerMode = 'minutes';
                                pendingTimerMin = Number(e.currentTarget.value);
                            }}
                        />
                        <div class="timer-ticks tabular-num">
                            <span>5 min</span>
                            <span>60 min</span>
                            <span>120 min</span>
                        </div>
                    </div>

                    <div class="timer-presets">
                        {#each [15, 25, 45] as m (m)}
                            <button
                                class="timer-chip"
                                class:selected={pendingTimerMode === 'minutes' && pendingTimerMin === m}
                                onclick={() => {
                                    pendingTimerMode = 'minutes';
                                    pendingTimerMin = m;
                                }}
                            >
                                {m} min
                            </button>
                        {/each}
                        <button
                            class="timer-chip"
                            class:selected={pendingTimerMode === 'track'}
                            onclick={() => {
                                pendingTimerMode = 'track';
                            }}
                        >
                            Fin canción
                        </button>
                    </div>

                    <div class="timer-actions">
                        <button
                            class="timer-btn-ghost"
                            onclick={() => {
                                appStore.setSleepTimer('off');
                                moreSheetOpen = false;
                            }}
                        >
                            Apagar
                        </button>
                        <button class="timer-btn-primary" onclick={confirmSleepTimer}>
                            Activar
                        </button>
                    </div>
                {/if}
            </div>
        </div>
    {/if}

    {#if coverLightboxOpen && backdropUrl}
        <div
            class="lightbox"
            role="dialog"
            aria-modal="true"
            aria-label="Vista previa de la portada"
            tabindex="-1"
            bind:this={lightboxEl}
            onclick={() => {
                coverLightboxOpen = false;
            }}
            onkeydown={(e) => {
                if (e.key === 'Escape') {
                    e.stopPropagation();
                    coverLightboxOpen = false;
                }
            }}
        >
            <img src={backdropUrl} alt={track?.albumTitle || 'Portada'} draggable="false" />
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
        --np-energy: 0;
        --e-low: 0;
        --e-mid: 0;
        --e-high: 0;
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

    .backdrop-layer :global(.backdrop-tile) {
        --art-opacity: 0.7;
    }

    .backdrop-layer :global(.backdrop-tile.light) {
        --art-opacity: 0.32;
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

    /* Live 3-band reactive bloom (lows / mids / highs): fades into pure #000 at bottom */
    .np-bloom-stage {
        position: absolute;
        inset: 0;
        pointer-events: none;
        opacity: 0.32;
        mask-image: linear-gradient(180deg, #000 0%, rgba(0, 0, 0, 0.78) 50%, transparent 86%);
        -webkit-mask-image: linear-gradient(180deg, #000 0%, rgba(0, 0, 0, 0.78) 50%, transparent 86%);
        transition: opacity 420ms var(--ease-out-soft);
    }

    .np-bloom-stage.live {
        opacity: 1;
    }

    .band-orb {
        position: absolute;
        border-radius: 50%;
        filter: blur(56px);
        will-change: transform, opacity;
    }

    .orb-low {
        width: min(74vw, 340px);
        height: min(74vw, 340px);
        top: -6%;
        left: -14%;
        background: radial-gradient(circle, var(--bloom-low), transparent 72%);
        opacity: calc(0.24 + var(--e-low) * 0.72);
        transform: scale(calc(0.84 + var(--e-low) * 0.56));
    }

    .orb-mid {
        width: min(64vw, 300px);
        height: min(64vw, 300px);
        top: 14%;
        right: -14%;
        background: radial-gradient(circle, var(--bloom-mid), transparent 72%);
        opacity: calc(0.2 + var(--e-mid) * 0.68);
        transform: scale(calc(0.86 + var(--e-mid) * 0.5));
    }

    .orb-high {
        width: min(52vw, 240px);
        height: min(52vw, 240px);
        top: 2%;
        left: 30%;
        background: radial-gradient(circle, var(--bloom-high), transparent 72%);
        opacity: calc(0.16 + var(--e-high) * 0.66);
        transform: scale(calc(0.82 + var(--e-high) * 0.52));
    }

    @media (prefers-reduced-motion: reduce) {
        .np-bloom-stage {
            display: none;
        }
    }

    /* Top bar */
    .np-topbar {
        position: relative;
        z-index: 20;
        height: var(--titlebar-height);
        display: flex;
        align-items: stretch;
        flex-shrink: 0;
        transition: opacity 900ms var(--ease-out-soft);
    }

    /* Desktop immersion: pointer activity wakes the bar; touch keeps it visible. */
    @media (hover: hover) and (pointer: fine) {
        .chrome-idle .np-topbar {
            opacity: 0;
            pointer-events: none;
        }

        .chrome-idle {
            cursor: none;
        }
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

    /* Loudness halo: --np-energy (0..1, eased by the view's rAF loop) drives glow and size. */
    .cover-glow {
        position: absolute;
        inset: -16%;
        border-radius: 50%;
        background: radial-gradient(closest-side, var(--accent-color-muted), transparent);
        opacity: calc(0.3 + var(--np-energy) * 0.7);
        transform: scale(calc(0.9 + var(--np-energy) * 0.17));
        pointer-events: none;
        will-change: opacity, transform;
    }

    /* Mirrored bottom edge of the cover: energy stretches and brightens it.
       Absolute + transform/opacity only, so loudness never triggers layout. */
    .cover-reflection {
        position: absolute;
        top: calc(100% + 2px);
        left: 0;
        right: 0;
        height: calc(var(--cover-size) * 0.1);
        overflow: hidden;
        pointer-events: none;
        background: linear-gradient(180deg, var(--accent-color-muted), transparent 78%);
        opacity: calc(0.14 + var(--np-energy) * 0.26);
        transform: scaleY(calc(0.55 + var(--np-energy) * 0.45));
        transform-origin: top center;
        mask-image: linear-gradient(180deg, #000 0%, transparent 100%);
        -webkit-mask-image: linear-gradient(180deg, #000 0%, transparent 100%);
        will-change: opacity, transform;
    }

    .cover-reflection img {
        position: absolute;
        top: 0;
        left: 0;
        width: 100%;
        height: var(--cover-size);
        object-fit: cover;
        border-radius: var(--cover-radius-md, var(--radius-md));
        transform: scaleY(-1);
    }

    .hero-cover {
        position: relative;
        width: 100%;
        height: 100%;
        display: block;
        cursor: zoom-in;
        border-radius: var(--cover-radius-lg);
        transition: transform 420ms var(--spring);
        view-transition-name: np-art;
    }

    .hero-cover:hover {
        transform: scale(1.015);
    }

    .cover-fade-wrap {
        position: absolute;
        inset: 0;
    }

    .cover-fade-layer {
        width: 100%;
        height: 100%;
    }

    .hero-meta {
        display: flex;
        flex-direction: column;
        gap: 6px;
        min-width: 0;
    }

    .sc-title {
        font-size: 20px;
        font-weight: 600;
        letter-spacing: -0.012em;
        line-height: 1.3;
        color: var(--text-primary);
        overflow-wrap: break-word;
        min-width: 0;
        /* Long track lists in the title must not push artist and album details off screen. */
        display: -webkit-box;
        -webkit-box-orient: vertical;
        line-clamp: 2;
        -webkit-line-clamp: 2;
        overflow: hidden;
    }

    .wide .sc-title {
        font-size: 30px;
        line-clamp: 3;
        -webkit-line-clamp: 3;
    }

    .sc-artist-row {
        min-width: 0;
        line-height: 1.35;
    }

    /* Inline so wrapped artist names start at the left edge, not after the bars. */
    .sc-artist-row :global(.playing-bars) {
        margin-right: 8px;
        vertical-align: -1px;
    }

    .sc-artist {
        display: inline;
        font-size: 15px;
        color: var(--text-primary);
        opacity: 0.82;
        overflow-wrap: break-word;
    }

    .sc-album {
        display: flex;
        flex-wrap: wrap;
        column-gap: 14px;
        font-size: 13px;
        color: var(--text-secondary);
    }

    .sc-quality {
        color: var(--text-muted);
    }

    /* Artist and album names navigate like the mini player's do. */
    .np-link {
        font: inherit;
        color: inherit;
        padding: 0;
        max-width: 100%;
        text-align: inherit;
    }

    .np-link:hover {
        color: var(--accent-text);
        text-decoration: underline;
        text-underline-offset: 3px;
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
        width: 34px;
        height: 36px;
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
        width: 18px;
        height: 18px;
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

    .love-btn {
        width: 44px;
        height: 44px;
        display: grid;
        place-items: center;
        border-radius: 50%;
        color: var(--text-secondary);
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            transform 260ms var(--spring);
    }

    .love-btn:hover {
        color: var(--text-primary);
    }

    .love-btn:active {
        transform: scale(0.86);
    }

    .love-btn.loved {
        color: var(--color-love);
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

    .mode-pill-wrap {
        flex: 1;
        display: flex;
        justify-content: center;
        align-items: center;
        min-width: 0;
    }

    .mode-pill {
        position: relative;
        display: inline-grid;
        grid-template-columns: 1fr 1fr;
        padding: 3px;
        border-radius: 999px;
        background: color-mix(in srgb, var(--text-primary) 9%, transparent);
        border: 1px solid var(--border-subtle);
    }

    .mode-pill-thumb {
        position: absolute;
        top: 3px;
        bottom: 3px;
        left: 3px;
        width: calc(50% - 3px);
        border-radius: 999px;
        background: var(--accent-color);
        transition: transform 240ms var(--spring);
        z-index: 0;
    }

    .mode-pill[data-mode='lyrics'] .mode-pill-thumb {
        transform: translateX(100%);
    }

    .mode-pill-btn {
        position: relative;
        z-index: 1;
        height: 32px;
        padding: 0 18px;
        font-size: 13px;
        font-weight: 600;
        color: var(--text-secondary);
        transition: color var(--dur-fast) ease;
    }

    .mode-pill-btn.active {
        color: var(--color-on-accent);
    }

    .hero-meta-row {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 10px;
        min-width: 0;
    }

    .hero-meta-row .hero-meta {
        flex: 1;
    }

    .mobile-inline-love {
        flex-shrink: 0;
        width: 48px;
        height: 48px;
    }

    .cover-stage.paused .hero-cover {
        transform: scale(0.95);
    }

    .cover-stage.paused .cover-reflection {
        opacity: 0.08;
    }

    .cover-wipe {
        position: absolute;
        inset: 0;
        display: grid;
        place-items: center;
        background: rgba(0, 0, 0, 0.52);
        border-radius: inherit;
        clip-path: circle(0% at var(--tap-x, 50%) var(--tap-y, 50%));
        transition: clip-path 280ms var(--ease-out-quart);
        pointer-events: none;
    }

    .cover-stage.paused .cover-wipe {
        clip-path: circle(150% at var(--tap-x, 50%) var(--tap-y, 50%));
    }

    .cover-wipe-pill {
        width: 64px;
        height: 64px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--accent-color);
        color: var(--color-on-accent);
        box-shadow: var(--shadow-lg);
    }

    /* Full-stage mobile Lyrics mode */
    .mobile-lyrics-stage {
        height: 100%;
        display: flex;
        flex-direction: column;
        padding: 4px 20px calc(74px + var(--safe-bottom));
        min-height: 0;
    }

    .ml-header {
        display: flex;
        align-items: center;
        gap: 10px;
        padding-bottom: 12px;
        border-bottom: 1px solid var(--border-subtle);
        flex-shrink: 0;
    }

    .ml-meta {
        flex: 1;
        min-width: 0;
    }

    .ml-title {
        font-size: 14.5px;
        font-weight: 600;
        color: var(--text-primary);
    }

    .ml-sub {
        font-size: 12.5px;
        color: var(--text-secondary);
    }

    .ml-body {
        flex: 1;
        min-height: 0;
        padding: 10px 0;
    }

    .ml-footer {
        display: flex;
        align-items: center;
        gap: 14px;
        padding-top: 8px;
        flex-shrink: 0;
    }

    .ml-progress {
        flex: 1;
        height: 3px;
        border-radius: 999px;
        background: color-mix(in srgb, var(--text-primary) 16%, transparent);
        overflow: hidden;
    }

    .ml-progress-fill {
        width: 100%;
        height: 100%;
        background: var(--accent-color);
        transform-origin: left center;
        will-change: transform;
    }

    .ml-play-btn {
        width: 48px;
        height: 48px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--accent-color);
        color: var(--color-on-accent);
        box-shadow: var(--shadow-md);
        flex-shrink: 0;
    }

    /* Clean floating "A continuación" pill on mobile — no harsh black slab cutting off Artist scroll */
    .mobile-queue-bar {
        position: absolute;
        left: 0;
        right: 0;
        bottom: 0;
        padding: 8px 16px calc(12px + var(--safe-bottom));
        display: flex;
        justify-content: center;
        pointer-events: none;
        z-index: 15;
    }

    .mobile-queue-pill {
        pointer-events: auto;
        display: inline-flex;
        align-items: center;
        gap: 8px;
        height: 44px;
        padding: 0 20px;
        border-radius: 999px;
        background: color-mix(in srgb, var(--bg-primary) 82%, var(--text-primary) 10%);
        border: 1px solid var(--border-strong);
        color: var(--text-primary);
        font-size: 13px;
        font-weight: 600;
        box-shadow: var(--shadow-md);
        transition: transform var(--dur-fast) var(--spring), background-color var(--dur-fast) ease;
    }

    .mobile-queue-pill:active {
        transform: scale(0.94);
    }

    .mq-count {
        font-size: 12px;
        color: var(--text-secondary);
        padding-left: 2px;
    }

    /* Pure-black monochrome options & sleep timer sheet */
    .more-backdrop {
        position: fixed;
        inset: 0;
        z-index: 140;
        background: rgba(0, 0, 0, 0.72);
        display: flex;
        align-items: flex-end;
    }

    .more-sheet {
        width: 100%;
        max-height: 82vh;
        overflow-y: auto;
        background: var(--bg-primary);
        border-top: 1px solid var(--border-strong);
        border-radius: 24px 24px 0 0;
        padding: 14px 16px calc(18px + var(--safe-bottom));
        display: flex;
        flex-direction: column;
        gap: 6px;
        animation: dp-sheet-up 200ms var(--ease-out-quart) both;
        outline: none;
    }

    .more-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 0 4px 10px;
        border-bottom: 1px solid var(--border-subtle);
        font-size: 15px;
        font-weight: 600;
    }

    .more-close,
    .more-back {
        min-width: 44px;
        height: 44px;
        border-radius: 999px;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 6px;
        color: var(--text-secondary);
        font-size: 13.5px;
    }

    .more-spacer {
        width: 44px;
    }

    .more-row {
        width: 100%;
        min-height: 48px;
        padding: 0 10px;
        border-radius: 12px;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        font-size: 14.5px;
        color: var(--text-primary);
    }

    .more-row:active {
        background: var(--bg-active);
    }

    .more-row-left {
        display: inline-flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
    }

    .more-row-val {
        font-size: 13px;
        color: var(--text-secondary);
        flex-shrink: 0;
    }

    .more-sublist {
        display: flex;
        flex-direction: column;
        padding: 4px 0 4px 28px;
        gap: 2px;
    }

    .more-subrow {
        min-height: 44px;
        padding: 0 10px;
        border-radius: 10px;
        text-align: left;
        font-size: 14px;
        color: var(--text-secondary);
    }

    .more-empty {
        padding: 8px 10px;
        font-size: 13px;
        color: var(--text-muted);
    }

    .timer-display {
        text-align: center;
        font-size: 36px;
        font-weight: 700;
        letter-spacing: -0.02em;
        padding: 12px 0 4px;
        color: var(--text-primary);
    }

    .timer-slider-wrap {
        padding: 4px 6px 8px;
    }

    .timer-slider-wrap input[type='range'] {
        width: 100%;
        height: 36px;
        accent-color: var(--accent-color);
        cursor: pointer;
    }

    .timer-ticks {
        display: flex;
        justify-content: space-between;
        font-size: 12px;
        color: var(--text-muted);
    }

    .timer-presets {
        display: flex;
        flex-wrap: wrap;
        justify-content: center;
        gap: 8px;
        padding: 6px 0 12px;
    }

    .timer-chip {
        height: 40px;
        padding: 0 16px;
        border-radius: 999px;
        border: 1px solid var(--border-strong);
        font-size: 13px;
        font-weight: 500;
        color: var(--text-secondary);
    }

    .timer-chip.selected {
        background: var(--accent-color);
        border-color: var(--accent-color);
        color: var(--color-on-accent);
        font-weight: 600;
    }

    .timer-actions {
        display: grid;
        grid-template-columns: 1fr 1fr;
        gap: 10px;
        padding-top: 4px;
    }

    .timer-btn-ghost,
    .timer-btn-primary {
        height: 48px;
        border-radius: 999px;
        font-size: 14px;
        font-weight: 600;
    }

    .timer-btn-ghost {
        border: 1px solid var(--border-strong);
        color: var(--text-primary);
    }

    .timer-btn-primary {
        background: var(--accent-color);
        color: var(--color-on-accent);
    }

    .artist-scroll-card {
        padding-bottom: calc(84px + var(--safe-bottom)) !important;
    }

    @media (max-width: 768px) {
        .np-topbar {
            height: calc(56px + var(--safe-top));
            padding: var(--safe-top) 8px 0;
            display: grid;
            grid-template-columns: 44px minmax(0, 1fr) 44px;
            align-items: center;
            gap: 4px;
        }

        /* The drawer lives inside this z-10 stacking context; lift it so the
           open queue covers the z-20 topbar instead of leaving it clickable. */
        .now-playing-shell.queue-open .np-workspace {
            z-index: 30;
        }

        .square-btn.back-btn,
        .square-btn.more-btn {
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
    }
</style>
