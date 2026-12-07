<script lang="ts">
    import {
        ArrowLeft,
        Disc3,
        Heart,
        Minimize2,
        Minus,
        Square,
        Star,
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
    import PlayingBars from '../components/PlayingBars.svelte';
    import QueueDrawer from '../components/QueueDrawer.svelte';
    import SleepTimerMenu from '../components/SleepTimerMenu.svelte';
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
    const UP_NEXT_NARROW = 5;

    interface Props {
        onBack: () => void;
    }

    let { onBack }: Props = $props();

    const wide = new MediaQuery('(min-width: 900px)');
    const narrow = new MediaQuery('(max-width: 768px)');
    const reduceMotion = new MediaQuery('(prefers-reduced-motion: reduce)');

    let coverLightboxOpen = $state(false);
    // Focus the lightbox while it is open so it receives Escape itself; hand focus back on close.
    let coverBtnEl = $state<HTMLButtonElement | null>(null);
    // Container that carries --np-energy; the only per-frame write in this view.
    let shellEl = $state<HTMLDivElement | null>(null);
    let lightboxEl = $state<HTMLDivElement | null>(null);
    let lightboxWasOpen = false;

    // Android hardware back closes the cover lightbox before returning to the collection.
    // Mirrors the lightbox render condition; a stale flag must not eat the press.
    const viewBack = (): boolean => {
        if (!coverLightboxOpen) return false;
        coverLightboxOpen = false;
        return Boolean(backdropUrl);
    };
    appStore.registerViewBack(viewBack);
    onDestroy(() => appStore.clearViewBack(viewBack));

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

    // Music energy: backend RMS (~4Hz) is eased at 60fps into --np-energy on the shell.
    // Plain local + direct DOM write, so loudness never re-renders Svelte state.
    let energy = 0;

    $effect(() => {
        const playing = isPlaying; // dependency: re-arm on play/pause transitions
        let lastWritten = energy;
        let lastTs = performance.now();
        let raf = 0;

        const frame = (now: number) => {
            const dt = Math.min(64, now - lastTs); // clamp after stalls/tab switches
            lastTs = now;
            const target = playing ? Math.min(1, appStore.playback.level * 2.5) : 0;

            if (reduceMotion.current) {
                energy = playing ? 0.55 : 0; // static: a fixed glow, no pulse
            } else {
                const tau = target > energy ? 120 : 400; // attack ~120ms, release ~400ms
                energy += (target - energy) * (1 - Math.exp(-dt / tau));
                if (Math.abs(target - energy) < 0.001) energy = target; // settle, stop writing
            }

            if (shellEl && energy !== lastWritten) {
                lastWritten = energy;
                shellEl.style.setProperty('--np-energy', energy.toFixed(3));
            }
            // Keep animating while playing, or while the pause tail is still visible.
            if (playing || energy > 0) raf = requestAnimationFrame(frame);
            else raf = 0;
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

    // Narrow layout: openNowPlaying('lyrics' | 'artist') scrolls to that section.
    let sectionEls = $state<Partial<Record<Section, HTMLElement>>>({});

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

    function selectSection(id: NowPlayingTab) {
        appStore.nowPlayingTab = id;
        upNext = false;
        if (!wide.current) scrollToSection(id);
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
    <!-- Backdrop modes: blurred cover (a tiny blurred tile scaled up), ambient gradient, minimal solid -->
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
    </div>

    <header class="np-topbar" class:android-ua={isAndroidUA}>
        <button
            class="square-btn back-btn"
            title="Volver (Esc)"
            aria-label="Volver"
            onclick={onBack}
        >
            <ArrowLeft size={18} />
        </button>

        {#if !wide.current && track}
            <div class="np-context">
                <span class="np-context-label">Reproduciendo</span>
                <button
                    class="np-context-name truncate np-link"
                    title="Ir al álbum"
                    onclick={() => appStore.goToAlbum(track.albumKey)}
                    >{track.albumTitle || 'Álbum desconocido'}</button
                >
            </div>
        {/if}

        <div class="drag-region" data-tauri-drag-region></div>

        <!-- On phones the footer transport hides zone-right, so the timer lives here. -->
        {#if narrow.current && (track || appStore.sleepTimerMode !== 'off')}
            <div class="np-timer-slot">
                <SleepTimerMenu side="bottom" variant="topbar" />
            </div>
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
            {:else}
                <section class="np-hero" bind:this={sectionEls.cover}>
                    <div class="hero-inner">
                        <div class="cover-stage">
                            <div class="cover-glow" aria-hidden="true"></div>
                            <button
                                class="hero-cover"
                                title="Ver portada completa" aria-label="Ver portada completa"
                                bind:this={coverBtnEl}
                                onclick={() => {
                                    if (backdropUrl) coverLightboxOpen = true;
                                }}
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
                            </button>
                            <div class="cover-reflection" aria-hidden="true">
                                {#if backdropUrl}
                                    <img src={backdropUrl} alt="" draggable="false" />
                                {/if}
                            </div>
                        </div>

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
                    <section class="np-section">
                        <div class="section-head">
                            <h2>A continuación</h2>
                            <button
                                class="text-btn"
                                onclick={() => {
                                    appStore.queueDrawerOpen = true;
                                }}
                            >
                                Ver cola
                            </button>
                        </div>
                        {#if upNextTracks.length === 0}
                            <p class="up-next-empty">No hay nada en cola después de esta canción.</p>
                        {:else}
                            <div class="up-next">
                                {#each upNextTracks.slice(0, UP_NEXT_NARROW) as t, j (`${t.id}-${upNextStart + j}`)}
                                    {@render upRow(t, upNextStart + j)}
                                {/each}
                            </div>
                        {/if}
                    </section>
                    <section class="np-section" bind:this={sectionEls.lyrics}>
                        <div class="section-head">
                            <h2>Letra</h2>
                            <span class="pane-note">{lyricsSourceLabel}</span>
                        </div>
                        <div class="lyrics-box">{@render lyricsBlock()}</div>
                    </section>
                    <section class="np-section" bind:this={sectionEls.artist}>
                        <div class="section-head">
                            <h2>Artista</h2>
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

    .np-timer-slot {
        display: flex;
        align-items: center;
        flex-shrink: 0;
        padding-right: 4px;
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

    /* Narrow top bar: centred context line, balanced against the back button. */
    .np-context {
        flex: 1;
        min-width: 0;
        margin-right: 44px;
        display: flex;
        flex-direction: column;
        align-items: center;
        text-align: center;
        line-height: 1.3;
    }

    .np-context-label {
        font-size: 12px;
        color: var(--text-secondary);
    }

    .np-context-name {
        max-width: 100%;
        font-size: 13.5px;
        font-weight: 500;
        color: var(--text-primary);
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

    .text-btn {
        min-height: 44px;
        padding: 0 4px;
        font-size: 13.5px;
        font-weight: 500;
        color: var(--text-secondary);
        transition: color var(--dur-fast) var(--ease-out-quart);
    }

    .text-btn:hover {
        color: var(--text-primary);
    }

    .np-section .up-next {
        height: auto;
        overflow: visible;
        padding-right: 0;
    }

    .np-section .up-row {
        min-height: 56px;
    }

    .np-section .up-next-empty {
        padding-top: 8px;
    }

    .section-head h2 {
        font-size: 20px;
        font-weight: 600;
        letter-spacing: -0.01em;
        color: var(--text-primary);
    }

    /* In-page lyrics: short window; the first line starts at the top, later ones settle in the centre. */
    .lyrics-box {
        height: min(44vh, 360px);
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

        /* The drawer lives inside this z-10 stacking context; lift it so the
           open queue covers the z-20 topbar instead of leaving it clickable. */
        .now-playing-shell.queue-open .np-workspace {
            z-index: 30;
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

        .np-context {
            margin-right: 0;
        }

        .star-btn {
            width: 40px;
            height: 44px;
        }

        .love-btn {
            width: 44px;
            height: 44px;
        }
    }

    @media (max-width: 380px) {
        .star-btn {
            width: 36px;
        }
    }
</style>
