<script lang="ts">
    import { onMount } from 'svelte';
    import {
        Disc3,
        Heart,
        Maximize2,
        Minus,
        SkipBack,
        SkipForward,
        X,
    } from 'lucide-svelte';
    import {
        closeWindow,
        formatDuration,
        formatTrackArtist,
        minimizeWindow,
        resolveArtworkUrl,
    } from '../api';
    import { appStore } from '../stores/app.svelte';
    import BloomCanvas from './BloomCanvas.svelte';
    import CoverArt from './CoverArt.svelte';
    import PlayGlyph from './PlayGlyph.svelte';
    import WavyProgressBar from './WavyProgressBar.svelte';

    let track = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);
    let artworkUrl = $derived(resolveArtworkUrl(track?.artworkId));
    let tapX = $state('50%');
    let tapY = $state('50%');
    let miniCoverEl = $state<HTMLButtonElement | null>(null);

    onMount(() => {
        // Enter flight: the mini cover arrives from the hero cover's last position.
        const from = appStore.miniCoverOrigin;
        appStore.miniCoverOrigin = null;
        const el = miniCoverEl;
        if (!from || !el || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
        const to = el.getBoundingClientRect();
        if (to.width < 1 || from.width < 1) return;
        const scale = from.width / to.width;
        const dx = from.left + from.width / 2 - (to.left + to.width / 2);
        const dy = from.top + from.height / 2 - (to.top + to.height / 2);
        if (Math.abs(scale - 1) < 0.03 && Math.hypot(dx, dy) < 10) return;
        el.animate(
            [
                {
                    transform: `translate3d(${dx.toFixed(1)}px, ${dy.toFixed(1)}px, 0) scale(${scale.toFixed(4)})`,
                },
                { transform: 'translate3d(0, 0, 0) scale(1)' },
            ],
            { duration: 460, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
        );
    });

    // Captured once: a View Transition mount must not start the sheet entrance.
    const enterAnimates = !appStore.viewTransitionActive;

    function onCoverClick(e: MouseEvent) {
        const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
        tapX = `${(((e.clientX - rect.left) / Math.max(1, rect.width)) * 100).toFixed(1)}%`;
        tapY = `${(((e.clientY - rect.top) / Math.max(1, rect.height)) * 100).toFixed(1)}%`;
        void appStore.togglePlayPause();
    }
</script>

<div class="mini-shell" class:dp-np-enter={enterAnimates}>
    <BloomCanvas
        artworkSrc={artworkUrl}
        intensity="full"
        bloomIntensity={appStore.settings.bloomIntensity ?? 'intense'}
        class="mini-bloom-bg"
    />

    <header class="mini-topbar">
        <button
            class="mini-tool-btn"
            title="Salir del minirreproductor"
            aria-label="Salir del minirreproductor"
            onclick={() => appStore.leaveMiniPlayer()}
        >
            <Maximize2 size={14} />
            <span>Ampliar</span>
        </button>

        <div class="drag-fill" data-tauri-drag-region></div>

        <div class="win-controls">
            <button
                class="win-btn"
                aria-label="Minimizar ventana"
                onclick={() => void minimizeWindow()}
            >
                <Minus size={13} />
            </button>
            <button
                class="win-btn close"
                aria-label="Cerrar ventana"
                onclick={() => void closeWindow()}
            >
                <X size={13} />
            </button>
        </div>
    </header>

    <div class="mini-body">
        {#if track}
            {#key track.id}
                <button
                    class="mini-cover"
                    bind:this={miniCoverEl}
                    class:paused={!isPlaying}
                    class:dp-cover-crossfade={!appStore.viewTransitionActive}
                    style="--tap-x: {tapX}; --tap-y: {tapY};"
                    aria-label={isPlaying ? 'Pausar' : 'Reproducir'}
                    onclick={onCoverClick}
                >
                    <CoverArt
                        artworkId={track.artworkId}
                        alt={track.albumTitle || track.title}
                        rounded="md"
                        shadow="lg"
                    />
                    <span class="mini-wipe" aria-hidden="true">
                        <span class="mini-wipe-circle"></span>
                        <span class="mini-wipe-pill">
                            <PlayGlyph playing={false} size={22} />
                        </span>
                    </span>
                </button>
            {/key}

            <div class="mini-meta">
                <h1 class="truncate">{track.title || track.fileName}</h1>
                <p class="truncate">{formatTrackArtist(track)}</p>
            </div>
        {:else}
            <div class="mini-empty">
                <Disc3 size={52} strokeWidth={1.25} />
                <p>Nada en reproducción</p>
            </div>
        {/if}

        <div class="mini-progress">
            <WavyProgressBar
                positionMs={appStore.playback.positionMs}
                durationMs={appStore.playback.durationMs}
                level={appStore.playback.level}
                {isPlaying}
                onSeek={(ms) => void appStore.seek(ms)}
            />
            <div class="mini-times tabular-num">
                <span>{formatDuration(appStore.playback.positionMs)}</span>
                <span>{formatDuration(appStore.playback.durationMs)}</span>
            </div>
        </div>

        <div class="mini-controls">
            <button
                class="ctrl-btn"
                class:loved={appStore.trackLove(track) === 1}
                disabled={!track}
                aria-label="Alternar Me gusta"
                onclick={() => {
                    if (track) void appStore.toggleTrackLove(track);
                }}
            >
                <Heart size={17} fill={appStore.trackLove(track) === 1 ? 'currentColor' : 'none'} />
            </button>

            <button
                class="ctrl-btn"
                aria-label="Canción anterior"
                onclick={() => void appStore.prevTrack()}
            >
                <SkipBack size={20} fill="currentColor" />
            </button>

            <button
                class="play-btn accent-transition"
                aria-label={isPlaying ? 'Pausar' : 'Reproducir'}
                onclick={() => void appStore.togglePlayPause()}
            >
                <PlayGlyph playing={isPlaying} size={22} />
            </button>

            <button
                class="ctrl-btn"
                aria-label="Siguiente canción"
                onclick={() => void appStore.nextTrack(true)}
            >
                <SkipForward size={20} fill="currentColor" />
            </button>

            <button
                class="ctrl-btn"
                title="Abrir reproducción actual"
                aria-label="Abrir reproducción actual"
                onclick={() => appStore.openNowPlaying('cover')}
            >
                <Disc3 size={17} />
            </button>
        </div>
    </div>
</div>

<style>
    .mini-shell {
        position: relative;
        isolation: isolate;
        width: 100%;
        height: 100%;
        display: flex;
        flex-direction: column;
        background: var(--bg-primary);
        overflow: hidden;
    }

    .mini-shell :global(.mini-bloom-bg) {
        z-index: -1;
    }

    .mini-topbar {
        position: relative;
        z-index: 2;
        height: 40px;
        display: flex;
        align-items: stretch;
        flex-shrink: 0;
        background: color-mix(in srgb, var(--bg-header) 36%, transparent);
    }

    .mini-tool-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 0 12px;
        font-size: 12px;
        font-weight: 500;
        color: var(--text-secondary);
    }

    .mini-tool-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .drag-fill {
        flex: 1;
    }

    .win-controls {
        display: flex;
    }

    .win-btn {
        width: 40px;
        height: 40px;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .win-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .win-btn.close:hover {
        background: var(--color-danger);
        color: var(--color-on-danger);
    }

    .mini-body {
        position: relative;
        z-index: 1;
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 16px;
        padding: 16px 28px 26px;
        max-width: 420px;
        width: 100%;
        margin: 0 auto;
    }

    .mini-cover {
        position: relative;
        width: min(260px, 56vw, 44vh);
        height: min(260px, 56vw, 44vh);
        padding: 0;
        border-radius: var(--cover-radius-md);
        overflow: hidden;
        cursor: pointer;
        transition: transform 200ms var(--ease-out-quart);
        view-transition-name: np-art;
    }

    .mini-cover.paused {
        transform: scale(0.96);
    }

    .mini-wipe {
        position: absolute;
        inset: 0;
        display: grid;
        place-items: center;
        pointer-events: none;
        overflow: hidden;
    }

    .mini-wipe-circle {
        position: absolute;
        left: var(--tap-x, 50%);
        top: var(--tap-y, 50%);
        width: 285%;
        aspect-ratio: 1;
        border-radius: 50%;
        background: rgba(0, 0, 0, 0.56);
        transform: translate(-50%, -50%) scale(0);
        opacity: 0;
        transition:
            transform 160ms var(--ease-out-quart),
            opacity 140ms ease;
    }

    .mini-cover.paused .mini-wipe-circle {
        transform: translate(-50%, -50%) scale(1);
        opacity: 1;
    }

    .mini-wipe-pill {
        position: relative;
        z-index: 1;
        width: 52px;
        height: 52px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--accent-color);
        color: var(--color-on-accent);
        box-shadow: var(--shadow-md);
        transform: scale(0.7);
        opacity: 0;
        transition:
            transform 180ms var(--ease-spring),
            opacity 140ms ease;
    }

    .mini-cover.paused .mini-wipe-pill {
        transform: scale(1);
        opacity: 1;
    }

    .mini-empty {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        color: var(--text-muted);
        padding: 36px 0;
    }

    .mini-meta {
        width: 100%;
        text-align: center;
    }

    .mini-meta h1 {
        font-size: 19px;
        font-weight: 600;
        letter-spacing: -0.015em;
    }

    .mini-meta p {
        font-size: 13px;
        color: var(--text-secondary);
        margin-top: 2px;
    }

    .mini-progress {
        width: 100%;
        display: flex;
        flex-direction: column;
        gap: 4px;
    }

    .mini-times {
        display: flex;
        justify-content: space-between;
        font-size: 11px;
        color: var(--text-muted);
    }

    .mini-controls {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 14px;
    }

    .ctrl-btn {
        width: 38px;
        height: 38px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        transition:
            color var(--dur-fast) ease,
            background-color var(--dur-fast) ease,
            transform var(--dur-fast) var(--ease-spring);
    }

    .ctrl-btn:hover:not(:disabled) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .ctrl-btn:active:not(:disabled) {
        transform: scale(0.88);
    }

    .ctrl-btn.loved {
        color: var(--color-love);
    }

    .play-btn {
        width: 48px;
        height: 48px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--accent-color);
        color: var(--color-on-accent);
        box-shadow: var(--shadow-md);
        transition:
            background-color var(--dur-fast) ease,
            transform var(--dur-fast) var(--ease-spring);
    }

    .play-btn:hover {
        background: var(--accent-color-hover);
        transform: scale(1.06);
    }

    .play-btn:active {
        transform: scale(0.92);
    }
</style>
