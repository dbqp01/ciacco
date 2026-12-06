<script lang="ts">
    import { Slider, Tooltip } from 'bits-ui';
    import {
        Heart,
        ListMusic,
        Repeat,
        Repeat1,
        Shuffle,
        SkipBack,
        SkipForward,
        UserRound,
        Volume1,
        Volume2,
        VolumeX,
    } from 'lucide-svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import PlayGlyph from './PlayGlyph.svelte';
    import { appStore } from '../stores/app.svelte';
    import CoverArt from './CoverArt.svelte';
    import SleepTimerMenu from './SleepTimerMenu.svelte';
    import WavyProgressBar from './WavyProgressBar.svelte';

    interface Props {
        mode?: 'collection' | 'now-playing';
    }

    let { mode = 'collection' }: Props = $props();

    let track = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);
    let volume = $derived(appStore.playback.volume);
    let progressRatio = $derived(
        appStore.playback.durationMs > 0
            ? Math.max(0, Math.min(1, appStore.playback.positionMs / appStore.playback.durationMs))
            : 0,
    );
    let artistNames = $derived(
        track ? (track.artists.length > 0 ? track.artists : track.albumArtists) : [],
    );
</script>

<footer
    class="playback-pane"
    class:translucent={mode === 'now-playing'}
    class:mode-collection={mode === 'collection'}
    class:mode-np={mode === 'now-playing'}
    class:has-track={Boolean(track)}
>
    {#if mode === 'collection' && track}
        <!-- Mobile floating mini bar (<= 768px only); hidden until something plays. -->
        <div class="mobile-mini-strip">
            <button
                class="mini-strip-main"
                aria-label="Abrir reproducción"
                onclick={() => appStore.openNowPlaying()}
            >
                <div class="mini-cover">
                    <CoverArt
                        artworkId={track?.artworkId ?? null}
                        alt={track?.albumTitle || track?.title || 'Nada en reproducción'}
                        size={42}
                        rounded="sm"
                    />
                </div>
                <div class="mini-meta">
                    <div class="mini-title truncate">
                        {track ? track.title || track.fileName : 'Nada en reproducción'}
                    </div>
                    <div class="mini-artist truncate">
                        {track ? formatTrackArtist(track) : 'Toca una canción para reproducirla'}
                    </div>
                </div>
            </button>
            <div class="mini-controls">
                <button
                    class="mini-ctrl-btn primary"
                    aria-label={isPlaying ? 'Pausar' : 'Reproducir'}
                    disabled={!track}
                    onclick={() => void appStore.togglePlayPause()}
                >
                    <PlayGlyph playing={isPlaying} size={22} />
                </button>
                <button
                    class="mini-ctrl-btn"
                    aria-label="Siguiente"
                    disabled={!track}
                    onclick={() => void appStore.nextTrack(true)}
                >
                    <SkipForward size={20} fill="currentColor" />
                </button>
                <SleepTimerMenu side="top" variant="topbar" />
            </div>
            <div class="mini-progress-track" aria-hidden="true">
                <div class="mini-progress-fill" style="transform: scaleX({progressRatio});"></div>
            </div>
        </div>
    {/if}

    <div class="controls-row">
        <!-- Left zone -->
        <div class="zone-left">
            {#if track}
                <button
                    class="cover-btn"
                    aria-label="Abrir reproducción"
                    onclick={() => appStore.openNowPlaying()}
                >
                    {#key track.id}
                        <div class="cover-crossfade-slot" class:dp-cover-crossfade={!appStore.viewTransitionActive}>
                            <CoverArt
                                artworkId={track.artworkId}
                                alt={track.albumTitle || track.title}
                                size={60}
                                rounded="sm"
                            />
                        </div>
                    {/key}
                </button>
                <div class="track-meta">
                    <button class="track-title truncate" onclick={() => appStore.openNowPlaying()}>
                        {track.title || track.fileName}
                    </button>
                    <div class="track-artist truncate">
                        {#if artistNames.length > 0}
                            {#each artistNames as name, i (name)}
                                <button class="artist-link" onclick={() => appStore.goToArtist(name)}
                                    >{name}</button
                                >{i < artistNames.length - 1 ? ', ' : ''}
                            {/each}
                        {:else}
                            {formatTrackArtist(track)}
                        {/if}
                    </div>
                </div>

                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="icon-btn love-btn {appStore.trackLove(track) === 1 ? 'loved' : ''}"
                        aria-label={appStore.trackLove(track) === 1 ? 'Quitar de Me gusta' : 'Me gusta'}
                        onclick={() => void appStore.toggleTrackLove(track)}
                    >
                        <Heart size={16} fill={appStore.trackLove(track) === 1 ? 'currentColor' : 'none'} />
                    </Tooltip.Trigger>
                    <Tooltip.Portal>
                        <Tooltip.Content class="dafhi-tooltip" side="top" sideOffset={8}>
                            {appStore.trackLove(track) === 1 ? 'Quitar de Me gusta' : 'Me gusta'}
                        </Tooltip.Content>
                    </Tooltip.Portal>
                </Tooltip.Root>
            {:else}
                <div class="idle-info">
                    <CoverArt artworkId={null} size={52} rounded="sm" />
                    <div class="track-meta">
                        <div class="track-title muted">Nada en reproducción</div>
                        <div class="track-artist">Elige una canción</div>
                    </div>
                </div>
            {/if}
        </div>

        <!-- Center zone: transport above, seek row below -->
        <div class="zone-center">
            <div class="transport">
                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="ctrl-btn toggle {appStore.playback.isShuffled ? 'active' : ''}"
                        aria-label="Aleatorio"
                        aria-pressed={appStore.playback.isShuffled}
                        onclick={() => appStore.toggleShuffle()}
                    >
                        <Shuffle size={mode === 'now-playing' ? 20 : 16} />
                    </Tooltip.Trigger>
                    <Tooltip.Portal>
                        <Tooltip.Content class="dafhi-tooltip" side="top" sideOffset={8}>
                            Shuffle
                        </Tooltip.Content>
                    </Tooltip.Portal>
                </Tooltip.Root>

                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="ctrl-btn"
                        aria-label="Anterior"
                        disabled={!track}
                        onclick={() => void appStore.prevTrack()}
                    >
                        <SkipBack size={mode === 'now-playing' ? 23 : 18} fill="currentColor" />
                    </Tooltip.Trigger>
                    <Tooltip.Portal>
                        <Tooltip.Content class="dafhi-tooltip" side="top" sideOffset={8}>
                            Previous (Ctrl+←)
                        </Tooltip.Content>
                    </Tooltip.Portal>
                </Tooltip.Root>

                <button
                    class="play-btn accent-transition"
                    aria-label={isPlaying ? 'Pausar' : 'Reproducir'}
                    disabled={!track}
                    onclick={() => void appStore.togglePlayPause()}
                >
                    <PlayGlyph playing={isPlaying} size={mode === 'now-playing' ? 26 : 22} />
                </button>

                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="ctrl-btn"
                        aria-label="Siguiente"
                        disabled={!track}
                        onclick={() => void appStore.nextTrack(true)}
                    >
                        <SkipForward size={mode === 'now-playing' ? 23 : 18} fill="currentColor" />
                    </Tooltip.Trigger>
                    <Tooltip.Portal>
                        <Tooltip.Content class="dafhi-tooltip" side="top" sideOffset={8}>
                            Next (Ctrl+→)
                        </Tooltip.Content>
                    </Tooltip.Portal>
                </Tooltip.Root>

                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="ctrl-btn toggle {appStore.playback.loopMode !== 'none' ? 'active' : ''}"
                        aria-label="Repetir"
                        onclick={() => appStore.cycleLoopMode()}
                    >
                        {#if appStore.playback.loopMode === 'one'}
                            <Repeat1 size={mode === 'now-playing' ? 20 : 16} />
                        {:else}
                            <Repeat size={mode === 'now-playing' ? 20 : 16} />
                        {/if}
                    </Tooltip.Trigger>
                    <Tooltip.Portal>
                        <Tooltip.Content class="dafhi-tooltip" side="top" sideOffset={8}>
                            Repeat: {appStore.playback.loopMode}
                        </Tooltip.Content>
                    </Tooltip.Portal>
                </Tooltip.Root>
            </div>

            <div class="seek-row tabular-num">
                <span class="time-pos">{formatDuration(appStore.playback.positionMs)}</span>
                <div class="seek-wave">
                    <WavyProgressBar
                        positionMs={appStore.playback.positionMs}
                        durationMs={appStore.playback.durationMs}
                        level={appStore.playback.level}
                        {isPlaying}
                        onSeek={(ms) => void appStore.seek(ms)}
                    />
                </div>
                <span class="time-dur">{formatDuration(appStore.playback.durationMs)}</span>
            </div>
        </div>

        <!-- Right zone: Sleep Timer / EQ / Queue / Volume -->
        <div class="zone-right">
            <!-- Sleep Timer dropdown -->
            <SleepTimerMenu side="top" />

            <!-- 10-Band EQ button -->

            <Tooltip.Root>
                <Tooltip.Trigger
                    class="icon-btn {appStore.queueDrawerOpen ? 'active' : ''}"
                    aria-label="Cola"
                    onclick={() => {
                        appStore.queueDrawerOpen = !appStore.queueDrawerOpen;
                    }}
                >
                    <ListMusic size={17} />
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dafhi-tooltip" side="top" sideOffset={8}>
                        Playback queue
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>

            <div class="volume-wrap">
                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="icon-btn"
                        aria-label="Silenciar"
                        onclick={() => void appStore.toggleMute()}
                    >
                        {#if appStore.playback.isMuted || volume === 0}
                            <VolumeX size={17} />
                        {:else if volume < 0.5}
                            <Volume1 size={17} />
                        {:else}
                            <Volume2 size={17} />
                        {/if}
                    </Tooltip.Trigger>
                    <Tooltip.Portal>
                        <Tooltip.Content class="dafhi-tooltip" side="top" sideOffset={8}>
                            {appStore.playback.isMuted || volume === 0
                                ? 'Activar sonido (M)'
                                : `Volumen ${Math.round(volume * 100)}% (M)`}
                        </Tooltip.Content>
                    </Tooltip.Portal>
                </Tooltip.Root>

                <Slider.Root
                    type="single"
                    class="vol-slider-root"
                    min={0}
                    max={1}
                    step={0.01}
                    value={volume}
                    onValueChange={(v) => appStore.setVolumeLive(v)}
                    onValueCommit={(v) => void appStore.setVolume(v)}
                >
                    {#snippet children()}
                        <span class="vol-track">
                            <Slider.Range class="vol-range" />
                        </span>
                        <Slider.Thumb index={0} class="vol-thumb" aria-label="Volumen" />
                    {/snippet}
                </Slider.Root>
            </div>
        </div>
    </div>
</footer>

<style>
    .playback-pane {
        height: var(--footer-height);
        display: flex;
        flex-direction: column;
        /* Glass over the app-wide ambient wash; the cover colour no longer stops at the footer edge. */
        background: color-mix(in srgb, var(--bg-footer) 66%, transparent);
        border-top: 1px solid var(--border-subtle);
        flex-shrink: 0;
        position: relative;
        z-index: 30;
    }

    /* Blur re-samples the animated bloom every frame. Desktop keeps the glass; touch
       gets a near-opaque footer instead, where the WebView can least afford it. */
    @media (hover: hover) and (pointer: fine) {
        .playback-pane {
            backdrop-filter: blur(22px) saturate(1.15);
        }
    }

    @media (hover: none) {
        .playback-pane {
            background: color-mix(in srgb, var(--bg-footer) 94%, transparent);
        }
    }

    .controls-row {
        flex: 1;
        display: grid;
        grid-template-columns: minmax(0, 1fr) minmax(320px, 560px) minmax(0, 1fr);
        align-items: center;
        padding: 0 18px 0 10px;
        gap: 20px;
        min-height: 0;
    }

    /* ---------- Left zone ---------- */
    .zone-left {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
    }





    .cover-btn {
        flex-shrink: 0;
        border-radius: var(--cover-radius-sm);
        box-shadow: var(--picture-shadow);
        transition: transform var(--dur-fast) var(--ease-out-quart);
    }

    @media (hover: hover) {
        .cover-btn:hover {
            transform: scale(1.04);
        }
    }

    .cover-btn:active {
        transform: scale(0.96);
    }

    .cover-crossfade-slot {
        width: 60px;
        height: 60px;
    }

    .idle-info {
        display: flex;
        align-items: center;
        gap: 12px;
        padding: 4px;
        opacity: 0.72;
    }

    .track-meta {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        min-width: 0;
        gap: 2px;
    }

    .track-title {
        max-width: 100%;
        font-size: 15px;
        font-weight: 600;
        color: var(--text-primary);
        text-align: left;
    }

    button.track-title:hover {
        text-decoration: underline;
        text-underline-offset: 3px;
    }

    .track-title.muted {
        color: var(--text-secondary);
        font-weight: 400;
    }

    .track-artist {
        max-width: 100%;
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    .artist-link {
        color: inherit;
        transition: color var(--dur-fast) var(--ease-out-quart);
    }

    .artist-link:hover {
        color: var(--text-primary);
        text-decoration: underline;
        text-underline-offset: 3px;
    }

    /* ---------- Center zone ---------- */
    .zone-center {
        display: flex;
        flex-direction: column;
        align-items: stretch;
        gap: 4px;
        min-width: 0;
    }

    .transport {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 14px;
    }

    .zone-center :global(.ctrl-btn) {
        position: relative;
        width: 34px;
        height: 34px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--ease-out-quart);
    }

    @media (hover: hover) {
        .zone-center :global(.ctrl-btn:hover) {
            background: var(--bg-hover);
            color: var(--text-primary);
        }
    }

    .zone-center :global(.ctrl-btn:active:not(:disabled)) {
        transform: scale(0.88);
    }

    .zone-center :global(.ctrl-btn.active) {
        color: var(--accent-text);
    }

    /* Active underline for shuffle / repeat */
    .zone-center :global(.ctrl-btn.toggle::after) {
        content: '';
        position: absolute;
        left: 50%;
        bottom: 2px;
        width: 12px;
        height: 2px;
        margin-left: -6px;
        border-radius: 999px;
        background: var(--accent-color);
        transform: scaleX(0);
        opacity: 0;
        transition:
            transform var(--dur-fast) var(--ease-out-quart),
            opacity var(--dur-fast) var(--ease-out-quart);
    }

    .zone-center :global(.ctrl-btn.toggle.active::after) {
        transform: scaleX(1);
        opacity: 1;
    }

    .play-btn {
        width: 42px;
        height: 42px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--accent-color);
        color: var(--color-on-accent);
        box-shadow: var(--shadow-sm);
        transition:
            background-color var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--spring);
    }

    @media (hover: hover) {
        .play-btn:hover {
            background: var(--accent-color-hover);
            transform: scale(1.06);
        }
    }

    .play-btn:active:not(:disabled) {
        transform: scale(0.92);
        background: var(--accent-color-hover);
    }

    .play-btn:disabled,
    .zone-center :global(.ctrl-btn:disabled),
    .mini-ctrl-btn:disabled {
        opacity: 0.45;
        cursor: not-allowed;
        box-shadow: none;
    }

    .play-btn:disabled:hover,
    .play-btn:disabled:active {
        background: var(--accent-color);
        transform: none;
    }

    .zone-center :global(.ctrl-btn:disabled:hover) {
        background: none;
        color: var(--text-secondary);
    }

    .play-btn :global(.play-nudge),
    .mini-ctrl-btn :global(.play-nudge) {
        transform: translateX(1px);
    }

    .seek-row {
        display: grid;
        grid-template-columns: 40px minmax(0, 1fr) 40px;
        grid-template-areas: 'pos wave dur';
        align-items: center;
        gap: 10px;
        font-size: 12px;
        color: var(--text-secondary);
    }

    .time-pos {
        grid-area: pos;
        text-align: right;
    }

    .time-dur {
        grid-area: dur;
        color: var(--text-muted);
    }

    .seek-wave {
        grid-area: wave;
        min-width: 0;
    }

    /* The wave is flush-top by default; here it sits inline between the time labels */
    .seek-wave :global(.wavy-flush) {
        margin: 0;
    }

    /* ---------- Right zone ---------- */
    .zone-right {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: 6px;
    }

    .playback-pane :global(.icon-btn) {
        width: 32px;
        height: 32px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--ease-out-quart);
    }

    @media (hover: hover) {
        .playback-pane :global(.icon-btn:hover) {
            background: var(--bg-hover);
            color: var(--text-primary);
        }
    }

    .playback-pane :global(.icon-btn:active:not(:disabled)) {
        transform: scale(0.88);
    }

    .playback-pane :global(.icon-btn.active) {
        color: var(--accent-text);
        background: var(--accent-soft);
    }

    .playback-pane :global(.love-btn) {
        flex-shrink: 0;
    }

    .playback-pane :global(.love-btn.loved) {
        color: var(--color-love);
        background: none;
    }

    .volume-wrap {
        display: flex;
        align-items: center;
        gap: 6px;
    }

    .volume-wrap :global(.vol-slider-root) {
        position: relative;
        display: flex;
        align-items: center;
        width: 96px;
        height: 20px;
        touch-action: none;
        cursor: pointer;
    }

    .vol-track {
        position: relative;
        flex: 1;
        height: 4px;
        border-radius: 999px;
        background: var(--border-strong);
        overflow: hidden;
    }

    .volume-wrap :global(.vol-range) {
        position: absolute;
        height: 100%;
        background: var(--accent-color);
        border-radius: 999px;
    }

    .volume-wrap :global(.vol-thumb) {
        display: block;
        width: 12px;
        height: 12px;
        border-radius: 50%;
        background: var(--accent-color);
        box-shadow: var(--shadow-sm);
        transform: scale(0.7);
        opacity: 0;
        transition:
            transform 120ms var(--ease-out-quart),
            opacity 120ms var(--ease-out-quart);
    }

    .volume-wrap:hover :global(.vol-thumb),
    .volume-wrap :global(.vol-thumb:focus-visible),
    .volume-wrap :global(.vol-thumb[data-active]) {
        transform: scale(1);
        opacity: 1;
    }

    .mobile-mini-strip {
        display: none;
    }

    @media (max-width: 1080px) {
        .controls-row {
            grid-template-columns: minmax(0, 1fr) minmax(260px, 420px) auto;
            gap: 14px;
        }

        .volume-wrap :global(.vol-slider-root) {
            width: 72px;
        }
    }

    @media (max-width: 768px) {
        /* Flat strip that shares the bottom nav's surface, instead of a floating pill. */
        .playback-pane.mode-collection {
            height: var(--mobile-mini-bar-height);
            padding: 0 12px;
            background: var(--bg-footer);
            border-top: 1px solid var(--border-subtle);
        }

        .playback-pane.mode-collection .controls-row {
            display: none;
        }

        /* Nothing playing: no empty strip above the bottom nav. */
        .playback-pane.mode-collection:not(.has-track) {
            display: none;
        }

        .playback-pane.mode-collection .mobile-mini-strip {
            display: flex;
            align-items: center;
            height: 100%;
            width: 100%;
            position: relative;
            gap: 6px;
        }

        .mini-progress-track {
            position: absolute;
            left: 12px;
            right: 12px;
            bottom: 0;
            height: 2px;
            border-radius: 999px;
            background: color-mix(in srgb, var(--text-primary) 10%, transparent);
            overflow: hidden;
            pointer-events: none;
        }

        .mini-progress-fill {
            width: 100%;
            height: 100%;
            background: var(--accent-color);
            transform-origin: left center;
            will-change: transform;
        }

        .mini-strip-main {
            flex: 1;
            min-width: 0;
            height: 100%;
            display: flex;
            align-items: center;
            gap: 12px;
            text-align: left;
            padding: 4px 4px 4px 0;
        }

        .mini-strip-main:active .mini-cover {
            transform: scale(0.94);
        }

        .mini-cover {
            width: 42px;
            height: 42px;
            flex-shrink: 0;
            border-radius: var(--cover-radius-sm);
            box-shadow: var(--picture-shadow);
            transition: transform var(--dur-fast) var(--ease-out-quart);
        }

        .mini-meta {
            flex: 1;
            min-width: 0;
            display: flex;
            flex-direction: column;
            gap: 2px;
        }

        .mini-title {
            font-size: 14px;
            font-weight: 600;
            line-height: 1.25;
            color: var(--text-primary);
        }

        .mini-artist {
            font-size: 12px;
            line-height: 1.25;
            color: var(--text-secondary);
        }

        .mini-controls {
            display: flex;
            align-items: center;
            gap: 2px;
            flex-shrink: 0;
        }

        .mini-ctrl-btn {
            position: relative;
            width: 40px;
            height: 40px;
            border-radius: 50%;
            display: grid;
            place-items: center;
            color: var(--text-secondary);
            transition:
                transform var(--dur-fast) var(--ease-out-quart),
                background-color var(--dur-fast) var(--ease-out-quart);
        }

        /* Keeps the visual glyph compact while the touch target stays 44px. */
        .mini-ctrl-btn::after {
            content: '';
            position: absolute;
            inset: -2px;
            border-radius: 50%;
        }

        .mini-ctrl-btn.primary {
            background: var(--accent-color);
            color: var(--color-on-accent);
        }

        .mobile-mini-strip :global(.sleep-timer-trigger.topbar) {
            height: 40px;
            min-height: 40px;
            padding: 0 8px;
        }

        .mini-ctrl-btn:active:not(:disabled) {
            transform: scale(0.88);
        }

        /* Now Playing mode: spacious thumb-friendly transport bar */
        .playback-pane.mode-np {
            height: auto;
            padding: 6px 16px calc(16px + var(--safe-bottom));
            background: var(--bg-footer);
            border-top: 0;
        }

        .playback-pane.mode-np .controls-row {
            display: flex;
            justify-content: center;
            padding: 0;
        }

        .playback-pane.mode-np .zone-left,
        .playback-pane.mode-np .zone-right {
            display: none;
        }

        .playback-pane.mode-np .zone-center {
            width: 100%;
            gap: 10px;
        }

        /* Seek row on top, times under the bar's ends */
        .playback-pane.mode-np .seek-row {
            order: -1;
            grid-template-columns: 1fr 1fr;
            grid-template-areas:
                'wave wave'
                'pos dur';
            row-gap: 2px;
            padding: 0 2px;
        }

        .playback-pane.mode-np .time-pos {
            text-align: left;
        }

        .playback-pane.mode-np .time-dur {
            text-align: right;
        }

        .playback-pane.mode-np .transport {
            width: 100%;
            max-width: 340px;
            margin: 0 auto;
            justify-content: space-between;
            gap: 8px;
        }

        .playback-pane.mode-np .zone-center :global(.ctrl-btn) {
            width: 48px;
            height: 48px;
        }

        .playback-pane.mode-np .play-btn {
            width: 62px;
            height: 62px;
        }
    }
</style>
