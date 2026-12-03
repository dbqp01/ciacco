<script lang="ts">
    import {
        Heart,
        ListMusic,
        Pause,
        Play,
        Repeat,
        Repeat1,
        Shuffle,
        SkipBack,
        SkipForward,
        Volume1,
        Volume2,
        VolumeX,
    } from 'lucide-svelte';
    import { formatTrackArtist } from '../api';
    import { appStore } from '../stores/app.svelte';
    import CoverArt from './CoverArt.svelte';
    import WavyProgressBar from './WavyProgressBar.svelte';

    let currentTrack = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);
    let volumePercent = $derived(Math.round(appStore.playback.volume * 100));
</script>

<footer class="playback-bar">
    <div class="track-section">
        <button
            class="track-trigger"
            title="Open Now Playing"
            onclick={() => appStore.openNowPlaying()}
        >
            <CoverArt
                artworkId={currentTrack?.artworkId}
                alt={currentTrack?.albumTitle ?? 'No track'}
                size={48}
                rounded="md"
            />
            <div class="track-meta">
                <div class="track-title truncate">
                    {currentTrack ? currentTrack.title || currentTrack.fileName : 'Not Playing'}
                </div>
                <div class="track-artist truncate">
                    {currentTrack ? formatTrackArtist(currentTrack) : 'Select a track to listen'}
                </div>
            </div>
        </button>

        {#if currentTrack}
            <button
                class="icon-btn love-btn"
                class:loved={currentTrack.love === 1}
                title={currentTrack.love === 1 ? 'Remove from favorites' : 'Love track'}
                aria-label="Love track"
                onclick={() => void appStore.toggleTrackLove(currentTrack)}
            >
                <Heart size={16} fill={currentTrack.love === 1 ? 'currentColor' : 'none'} />
            </button>
        {/if}
    </div>

    <div class="center-section">
        <div class="controls">
            <button
                class="ctrl-btn"
                class:active={appStore.playback.isShuffled}
                title="Shuffle"
                aria-label="Toggle shuffle"
                onclick={() => appStore.toggleShuffle()}
            >
                <Shuffle size={15} />
            </button>

            <button
                class="ctrl-btn"
                title="Previous track"
                aria-label="Previous track"
                disabled={!currentTrack}
                onclick={() => void appStore.prevTrack()}
            >
                <SkipBack size={18} />
            </button>

            <button
                class="play-btn accent-transition"
                title={isPlaying ? 'Pause' : 'Play'}
                aria-label={isPlaying ? 'Pause' : 'Play'}
                onclick={() => void appStore.togglePlayPause()}
            >
                {#if isPlaying}
                    <Pause size={18} fill="currentColor" />
                {:else}
                    <Play size={18} fill="currentColor" class="play-offset" />
                {/if}
            </button>

            <button
                class="ctrl-btn"
                title="Next track"
                aria-label="Next track"
                disabled={!currentTrack}
                onclick={() => void appStore.nextTrack()}
            >
                <SkipForward size={18} />
            </button>

            <button
                class="ctrl-btn"
                class:active={appStore.playback.loopMode !== 'none'}
                title={`Repeat: ${appStore.playback.loopMode}`}
                aria-label="Cycle repeat mode"
                onclick={() => appStore.cycleLoopMode()}
            >
                {#if appStore.playback.loopMode === 'one'}
                    <Repeat1 size={15} />
                {:else}
                    <Repeat size={15} />
                {/if}
            </button>
        </div>

        <WavyProgressBar
            positionMs={appStore.playback.positionMs}
            durationMs={appStore.playback.durationMs}
            {isPlaying}
            onSeek={(ms) => void appStore.seek(ms)}
        />
    </div>

    <div class="right-section">
        <div class="volume-wrap">
            <button
                class="icon-btn"
                title={appStore.playback.isMuted || volumePercent === 0 ? 'Unmute' : 'Mute'}
                aria-label="Toggle mute"
                onclick={() => void appStore.toggleMute()}
            >
                {#if appStore.playback.isMuted || volumePercent === 0}
                    <VolumeX size={16} />
                {:else if volumePercent < 50}
                    <Volume1 size={16} />
                {:else}
                    <Volume2 size={16} />
                {/if}
            </button>
            <input
                type="range"
                min="0"
                max="100"
                value={volumePercent}
                class="volume-slider"
                aria-label="Volume"
                oninput={(e) => {
                    const val = Number(e.currentTarget.value) / 100;
                    void appStore.setVolume(val);
                }}
            />
        </div>

        <button
            class="icon-btn queue-btn"
            class:active={appStore.queueDrawerOpen}
            title="Playback queue"
            aria-label="Toggle playback queue"
            onclick={() => {
                appStore.queueDrawerOpen = !appStore.queueDrawerOpen;
            }}
        >
            <ListMusic size={17} />
            {#if appStore.playback.queue.length > 0}
                <span class="queue-count">{appStore.playback.queue.length}</span>
            {/if}
        </button>
    </div>
</footer>

<style>
    .playback-bar {
        height: 82px;
        flex-shrink: 0;
        background: var(--bg-secondary);
        border-top: 1px solid var(--border-subtle);
        display: grid;
        grid-template-columns: minmax(210px, 290px) 1fr minmax(180px, 240px);
        align-items: center;
        gap: 16px;
        padding: 0 16px;
        z-index: 20;
    }

    .track-section {
        display: flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
    }

    .track-trigger {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
        flex: 1;
        text-align: left;
        padding: 4px;
        border-radius: var(--radius-md);
    }

    .track-trigger:hover {
        background: var(--bg-hover);
    }

    .track-meta {
        min-width: 0;
        flex: 1;
    }

    .track-title {
        font-size: 13.5px;
        font-weight: 600;
        color: var(--text-primary);
    }

    .track-artist {
        font-size: 12px;
        color: var(--text-secondary);
    }

    .center-section {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 4px;
        max-width: 620px;
        width: 100%;
        margin: 0 auto;
    }

    .controls {
        display: flex;
        align-items: center;
        gap: 10px;
    }

    .ctrl-btn {
        width: 30px;
        height: 30px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .ctrl-btn:hover:not(:disabled) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .ctrl-btn.active {
        color: var(--accent-color);
        background: var(--accent-color-subtle);
    }

    .play-btn {
        width: 38px;
        height: 38px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--accent-color);
        color: #ffffff;
        box-shadow: 0 4px 14px var(--accent-color-muted);
    }

    .play-btn:hover {
        background: var(--accent-color-hover);
        transform: scale(1.04);
    }

    .play-btn:active {
        transform: scale(0.97);
    }

    .play-btn :global(.play-offset) {
        margin-left: 2px;
    }

    .right-section {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: 10px;
    }

    .volume-wrap {
        display: flex;
        align-items: center;
        gap: 6px;
    }

    .volume-slider {
        width: 92px;
        accent-color: var(--accent-color);
        cursor: pointer;
    }

    .icon-btn {
        width: 32px;
        height: 32px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        position: relative;
    }

    .icon-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .icon-btn.active {
        color: var(--accent-color);
        background: var(--accent-color-muted);
    }

    .love-btn.loved {
        color: #f43f5e;
    }

    .queue-btn {
        width: auto;
        padding: 0 8px;
        display: flex;
        align-items: center;
        gap: 5px;
    }

    .queue-count {
        font-size: 11px;
        font-weight: 600;
    }
</style>
