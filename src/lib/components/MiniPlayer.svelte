<script lang="ts">
    import {
        Disc3,
        Heart,
        Maximize2,
        Minus,
        Pause,
        Play,
        SkipBack,
        SkipForward,
        X,
    } from 'lucide-svelte';
    import {
        closeWindow,
        formatDuration,
        formatTrackArtist,
        minimizeWindow,
    } from '../api';
    import { appStore } from '../stores/app.svelte';
    import CoverArt from './CoverArt.svelte';
    import WavyProgressBar from './WavyProgressBar.svelte';

    let track = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);

    // Captured once: a View Transition mount must not start the sheet entrance.
    const enterAnimates = !appStore.viewTransitionActive;
</script>

<div class="mini-shell" class:dp-np-enter={enterAnimates}>
    <header class="mini-topbar">
        <button
            class="mini-tool-btn"
            title="Salir del minirreproductor"
            aria-label="Salir del minirreproductor"
            onclick={() => appStore.setMiniPlayerMode(false)}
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
                <div class="mini-cover" class:dp-cover-crossfade={!appStore.viewTransitionActive}>
                    <CoverArt
                        artworkId={track.artworkId}
                        alt={track.albumTitle || track.title}
                        rounded="md"
                        shadow="lg"
                    />
                </div>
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
                <Heart size={16} fill={appStore.trackLove(track) === 1 ? 'currentColor' : 'none'} />
            </button>

            <button
                class="ctrl-btn"
                aria-label="Canción anterior"
                onclick={() => void appStore.prevTrack()}
            >
                <SkipBack size={19} />
            </button>

            <button
                class="play-btn accent-transition"
                aria-label={isPlaying ? 'Pausar' : 'Reproducir'}
                onclick={() => void appStore.togglePlayPause()}
            >
                {#if isPlaying}
                    <Pause size={20} fill="currentColor" />
                {:else}
                    <Play size={20} fill="currentColor" />
                {/if}
            </button>

            <button
                class="ctrl-btn"
                aria-label="Siguiente canción"
                onclick={() => void appStore.nextTrack(true)}
            >
                <SkipForward size={19} />
            </button>

            <button
                class="ctrl-btn"
                title="Abrir reproducción actual"
                aria-label="Abrir reproducción actual"
                onclick={() => appStore.openNowPlaying('cover')}
            >
                <Disc3 size={16} />
            </button>
        </div>
    </div>
</div>

<style>
    .mini-shell {
        width: 100%;
        height: 100%;
        display: flex;
        flex-direction: column;
        background: radial-gradient(
            circle at 50% 24%,
            var(--accent-soft) 0%,
            var(--bg-primary) 64%
        );
        overflow: hidden;
    }

    .mini-topbar {
        height: 40px;
        display: flex;
        align-items: stretch;
        flex-shrink: 0;
        background: var(--bg-header);
        border-bottom: 1px solid var(--border-subtle);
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
        background: var(--accent-color);
        color: var(--color-on-accent);
    }

    .win-btn.close:hover {
        background: var(--color-danger);
        color: var(--color-on-danger);
    }

    .mini-body {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 16px;
        padding: 20px 28px 26px;
        max-width: 420px;
        width: 100%;
        margin: 0 auto;
    }

    .mini-cover {
        width: min(260px, 56vw, 44vh);
        height: min(260px, 56vw, 44vh);
        view-transition-name: np-art;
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
        font-weight: 500;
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
        width: 36px;
        height: 36px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .ctrl-btn:hover:not(:disabled) {
        background: var(--bg-hover);
        color: var(--text-primary);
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
    }

    .play-btn:hover {
        background: var(--accent-color-hover);
        transform: scale(1.05);
    }
</style>
