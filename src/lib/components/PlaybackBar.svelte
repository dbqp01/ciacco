<script lang="ts">
    import { DropdownMenu, Slider, Tooltip } from 'bits-ui';
    import {
        Activity,
        Check,
        Disc3,
        Heart,
        ListMusic,
        MessageSquareQuote,
        Pause,
        Play,
        Repeat,
        Repeat1,
        Shuffle,
        SkipBack,
        SkipForward,
        SlidersVertical,
        Timer,
        UserRound,
        Volume1,
        Volume2,
        VolumeX,
    } from 'lucide-svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import { appStore } from '../stores/app.svelte';
    import type { NowPlayingTab, SleepTimerMode } from '../types';
    import CoverArt from './CoverArt.svelte';
    import WavyProgressBar from './WavyProgressBar.svelte';

    interface Props {
        mode?: 'collection' | 'now-playing';
    }

    let { mode = 'collection' }: Props = $props();

    let track = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);
    let volume = $derived(appStore.playback.volume);
    let eqEnabled = $derived(appStore.equalizer.enabled);
    let sleepBadge = $derived(appStore.sleepTimerBadge);
    let progressRatio = $derived(
        appStore.playback.durationMs > 0
            ? Math.max(0, Math.min(1, appStore.playback.positionMs / appStore.playback.durationMs))
            : 0,
    );

    const npTabs: { id: NowPlayingTab; label: string }[] = [
        { id: 'cover', label: 'Showcase' },
        { id: 'lyrics', label: 'Synced lyrics' },
        { id: 'artist', label: 'Artist info' },
        { id: 'visualizer', label: 'FFT visualizer' },
    ];

    const sleepOptions: { mode: SleepTimerMode; label: string }[] = [
        { mode: 'off', label: 'Off' },
        { mode: '15', label: '15 min' },
        { mode: '30', label: '30 min' },
        { mode: '45', label: '45 min' },
        { mode: '60', label: '60 min' },
        { mode: 'track', label: 'End of current track' },
    ];
</script>

<footer
    class="playback-pane"
    class:translucent={mode === 'now-playing'}
    class:mode-collection={mode === 'collection'}
    class:mode-np={mode === 'now-playing'}
>
    {#if mode === 'collection'}
        <!-- Sleek Mobile Mini Playback Strip (<= 768px only) -->
        <div class="mobile-mini-strip">
            <div class="mini-progress-track" aria-hidden="true">
                <div
                    class="mini-progress-fill"
                    style="transform: scaleX({progressRatio});"
                ></div>
            </div>
            <button
                class="mini-strip-main"
                aria-label="Open Now Playing"
                onclick={() => appStore.openNowPlaying()}
            >
                <div class="mini-cover">
                    <CoverArt
                        artworkId={track?.artworkId ?? null}
                        alt={track?.albumTitle || track?.title || 'Nothing playing'}
                        size={42}
                        rounded="sm"
                    />
                </div>
                <div class="mini-meta">
                    <div class="mini-title truncate">
                        {track ? track.title || track.fileName : 'Nothing playing'}
                    </div>
                    <div class="mini-artist truncate">
                        {track ? formatTrackArtist(track) : 'Tap any track to play'}
                    </div>
                </div>
            </button>
            <div class="mini-controls">
                <button
                    class="mini-ctrl-btn primary"
                    aria-label={isPlaying ? 'Pause' : 'Play'}
                    disabled={!track}
                    onclick={() => void appStore.togglePlayPause()}
                >
                    {#if isPlaying}
                        <Pause size={20} fill="currentColor" />
                    {:else}
                        <Play size={20} fill="currentColor" class="play-nudge" />
                    {/if}
                </button>
                <button
                    class="mini-ctrl-btn"
                    aria-label="Next track"
                    disabled={!track}
                    onclick={() => void appStore.nextTrack(true)}
                >
                    <SkipForward size={20} />
                </button>
            </div>
        </div>
    {/if}

    <!-- Full-width wavy progress bar flush along top edge -->
    <div class="wavy-wrap">
        <WavyProgressBar
            positionMs={appStore.playback.positionMs}
            durationMs={appStore.playback.durationMs}
            {isPlaying}
            onSeek={(ms) => void appStore.seek(ms)}
        />
    </div>

    {#if mode === 'now-playing'}
        <div class="mobile-np-times tabular-num" aria-label="Playback time">
            <span>{formatDuration(appStore.playback.positionMs)}</span>
            <span>{formatDuration(appStore.playback.durationMs)}</span>
        </div>
    {/if}

    <div class="controls-row">
        <!-- Left zone -->
        <div class="zone-left">
            {#if mode === 'now-playing'}
                <!-- Dopamine's iconic bottom-left Now Playing sub-view icon strip -->
                <div class="np-strip" role="tablist" aria-label="Now Playing views">
                    {#each npTabs as tab (tab.id)}
                        <Tooltip.Root>
                            <Tooltip.Trigger
                                class="np-icon-btn {appStore.nowPlayingTab === tab.id ? 'active' : ''}"
                                role="tab"
                                aria-selected={appStore.nowPlayingTab === tab.id}
                                aria-label={tab.label}
                                onclick={() => {
                                    appStore.nowPlayingTab = tab.id;
                                }}
                            >
                                {#if tab.id === 'cover'}
                                    <Disc3 size={18} />
                                {:else if tab.id === 'lyrics'}
                                    <MessageSquareQuote size={18} />
                                {:else if tab.id === 'artist'}
                                    <UserRound size={18} />
                                {:else}
                                    <Activity size={18} />
                                {/if}
                            </Tooltip.Trigger>
                            <Tooltip.Portal>
                                <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                                    {tab.label}
                                </Tooltip.Content>
                            </Tooltip.Portal>
                        </Tooltip.Root>
                    {/each}
                </div>
            {:else if track}
                <button
                    class="now-playing-trigger"
                    onclick={() => appStore.openNowPlaying()}
                >
                    {#key track.id}
                        <div class="cover-crossfade-slot dp-cover-crossfade">
                            <CoverArt
                                artworkId={track.artworkId}
                                alt={track.albumTitle || track.title}
                                size={56}
                                rounded="sm"
                            />
                        </div>
                    {/key}
                    <div class="track-meta">
                        <div class="track-title truncate">{track.title || track.fileName}</div>
                        <div class="track-artist truncate">{formatTrackArtist(track)}</div>
                    </div>
                </button>

                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="icon-btn love-btn {track.love === 1 ? 'loved' : ''}"
                        aria-label={track.love === 1 ? 'Remove from loved' : 'Love track'}
                        onclick={() => void appStore.toggleTrackLove(track)}
                    >
                        <Heart size={15} fill={track.love === 1 ? 'currentColor' : 'none'} />
                    </Tooltip.Trigger>
                    <Tooltip.Portal>
                        <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                            {track.love === 1 ? 'Remove from loved' : 'Love track'}
                        </Tooltip.Content>
                    </Tooltip.Portal>
                </Tooltip.Root>
            {:else}
                <div class="idle-info">
                    <CoverArt artworkId={null} size={52} rounded="sm" />
                    <div class="track-meta">
                        <div class="track-title muted">Nothing playing</div>
                        <div class="track-artist">Select a track to play</div>
                    </div>
                </div>
            {/if}
        </div>

        <!-- Center zone: Repeat / Prev / Play-Pause / Next / Shuffle -->
        <div class="zone-center">
            <Tooltip.Root>
                <Tooltip.Trigger
                    class="ctrl-btn {appStore.playback.loopMode !== 'none' ? 'active' : ''}"
                    aria-label="Cycle repeat mode"
                    onclick={() => appStore.cycleLoopMode()}
                >
                    {#if appStore.playback.loopMode === 'one'}
                        <Repeat1 size={16} />
                    {:else}
                        <Repeat size={16} />
                    {/if}
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                        Repeat: {appStore.playback.loopMode}
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>

            <Tooltip.Root>
                <Tooltip.Trigger
                    class="ctrl-btn"
                    aria-label="Previous track"
                    disabled={!track}
                    onclick={() => void appStore.prevTrack()}
                >
                    <SkipBack size={18} />
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                        Previous (Ctrl+←)
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>

            <button
                class="play-btn accent-transition"
                aria-label={isPlaying ? 'Pause' : 'Play'}
                disabled={!track}
                onclick={() => void appStore.togglePlayPause()}
            >
                {#if isPlaying}
                    <Pause size={18} fill="currentColor" />
                {:else}
                    <Play size={18} fill="currentColor" class="play-nudge" />
                {/if}
            </button>

            <Tooltip.Root>
                <Tooltip.Trigger
                    class="ctrl-btn"
                    aria-label="Next track"
                    disabled={!track}
                    onclick={() => void appStore.nextTrack(true)}
                >
                    <SkipForward size={18} />
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                        Next (Ctrl+→)
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>

            <Tooltip.Root>
                <Tooltip.Trigger
                    class="ctrl-btn {appStore.playback.isShuffled ? 'active' : ''}"
                    aria-label="Toggle shuffle"
                    onclick={() => appStore.toggleShuffle()}
                >
                    <Shuffle size={16} />
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                        Shuffle
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>
        </div>

        <!-- Right zone: Time / Sleep Timer / EQ / Queue / Volume -->
        <div class="zone-right">
            <div class="time-readout tabular-num" aria-label="Playback time">
                <span>{formatDuration(appStore.playback.positionMs)}</span>
                <span class="time-sep">/</span>
                <span class="time-total">{formatDuration(appStore.playback.durationMs)}</span>
            </div>

            <!-- Sleep Timer dropdown -->
            <DropdownMenu.Root>
                <DropdownMenu.Trigger
                    class="timer-trigger {sleepBadge ? 'active' : ''}"
                    aria-label="Sleep timer"
                >
                    <Timer size={16} />
                    {#if sleepBadge}
                        <span class="timer-badge tabular-num">{sleepBadge}</span>
                    {/if}
                </DropdownMenu.Trigger>
                <DropdownMenu.Portal>
                    <DropdownMenu.Content class="dopamine-menu-content" side="top" sideOffset={8} align="end">
                        <div class="menu-caption">Sleep Timer</div>
                        {#each sleepOptions as opt (opt.mode)}
                            <DropdownMenu.Item
                                class="dopamine-menu-item"
                                onSelect={() => appStore.setSleepTimer(opt.mode)}
                            >
                                <span>{opt.label}</span>
                                {#if appStore.sleepTimerMode === opt.mode}
                                    <Check size={13} />
                                {/if}
                            </DropdownMenu.Item>
                        {/each}
                    </DropdownMenu.Content>
                </DropdownMenu.Portal>
            </DropdownMenu.Root>

            <!-- 10-Band EQ button -->
            <Tooltip.Root>
                <Tooltip.Trigger
                    class="icon-btn {eqEnabled || appStore.eqModalOpen ? 'active' : ''}"
                    aria-label="10-Band Equalizer"
                    onclick={() => {
                        appStore.eqModalOpen = !appStore.eqModalOpen;
                    }}
                >
                    <SlidersVertical size={16} />
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                        Equalizer {eqEnabled ? `(${appStore.equalizer.preset})` : '(E)'}
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>

            <Tooltip.Root>
                <Tooltip.Trigger
                    class="icon-btn {appStore.queueDrawerOpen ? 'active' : ''}"
                    aria-label="Toggle playback queue"
                    onclick={() => {
                        appStore.queueDrawerOpen = !appStore.queueDrawerOpen;
                    }}
                >
                    <ListMusic size={17} />
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                        Playback queue
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>

            <div class="volume-wrap">
                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="icon-btn"
                        aria-label="Toggle mute"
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
                        <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                            {appStore.playback.isMuted || volume === 0
                                ? 'Unmute (M)'
                                : `Volume ${Math.round(volume * 100)}% (M)`}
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
                    onValueChange={(v) => void appStore.setVolume(v)}
                >
                    {#snippet children()}
                        <span class="vol-track">
                            <Slider.Range class="vol-range" />
                        </span>
                        <Slider.Thumb index={0} class="vol-thumb" aria-label="Volume" />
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
        background: var(--bg-footer);
        flex-shrink: 0;
        position: relative;
        z-index: 30;
    }

    .playback-pane.translucent {
        background: var(--bg-footer);
    }

    .controls-row {
        flex: 1;
        display: grid;
        grid-template-columns: 1fr auto 1fr;
        align-items: center;
        padding: 0 18px 0 12px;
        gap: 12px;
        min-height: 0;
    }

    .zone-left {
        display: flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
    }

    .np-strip {
        display: flex;
        align-items: center;
        gap: 4px;
        padding-left: 6px;
    }

    .np-strip :global(.np-icon-btn) {
        width: 38px;
        height: 38px;
        border-radius: var(--radius-md);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .np-strip :global(.np-icon-btn:hover) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .np-strip :global(.np-icon-btn.active) {
        color: var(--accent-text);
        background: var(--accent-color-subtle);
    }

    .now-playing-trigger {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
        padding: 4px 8px 4px 4px;
        border-radius: var(--radius-md);
        text-align: left;
    }

    .now-playing-trigger:hover {
        background: var(--bg-hover);
    }

    .cover-crossfade-slot {
        width: 56px;
        height: 56px;
        flex-shrink: 0;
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
        min-width: 0;
        gap: 1px;
    }

    .track-title {
        font-size: 13.5px;
        font-weight: 500;
        color: var(--text-primary);
    }

    .track-title.muted {
        color: var(--text-secondary);
        font-weight: 400;
    }

    .track-artist {
        font-size: 12px;
        color: var(--text-secondary);
    }

    .zone-center {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 10px;
    }

    .zone-center :global(.ctrl-btn) {
        width: 34px;
        height: 34px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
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

    .play-btn {
        width: 42px;
        height: 42px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--accent-color);
        color: var(--color-on-accent);
        box-shadow: var(--shadow-sm);
    }

    @media (hover: hover) {
        .play-btn:hover {
            background: var(--accent-color-hover);
            transform: scale(1.04);
        }
    }

    .play-btn:active:not(:disabled) {
        transform: scale(0.92);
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

    .play-btn :global(.play-nudge) {
        transform: translateX(1px);
    }

    .zone-right {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: 6px;
    }

    .time-readout {
        font-size: 12px;
        color: var(--text-secondary);
        margin-right: 4px;
        white-space: nowrap;
    }

    .time-sep {
        margin: 0 3px;
        color: var(--text-muted);
    }

    .time-total {
        color: var(--text-muted);
    }

    .playback-pane :global(.icon-btn) {
        width: 32px;
        height: 32px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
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
    }

    .playback-pane :global(.timer-trigger) {
        height: 32px;
        min-width: 32px;
        padding: 0 7px;
        border-radius: var(--radius-sm);
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 5px;
        color: var(--text-secondary);
    }

    .playback-pane :global(.timer-trigger:hover) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .playback-pane :global(.timer-trigger.active) {
        color: var(--accent-text);
        background: var(--accent-soft);
    }

    .timer-badge {
        font-size: 11px;
        font-weight: 600;
        line-height: 1;
    }

    .menu-caption {
        padding: 4px 10px 6px;
        font-size: 11px;
        font-weight: 500;
        color: var(--text-muted);
    }

    .playback-pane :global(.love-btn.loved) {
        color: var(--color-love);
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
        width: 88px;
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
        background: var(--text-primary);
        border: 2px solid var(--accent-color);
        box-shadow: var(--shadow-sm);
        transition: transform 120ms var(--ease-out-quart);
    }

    .volume-wrap :global(.vol-thumb:hover),
    .volume-wrap :global(.vol-thumb:focus-visible) {
        transform: scale(1.18);
    }

    .mobile-mini-strip,
    .mobile-np-times {
        display: none;
    }

    .wavy-wrap {
        width: 100%;
        flex-shrink: 0;
    }

    @media (max-width: 920px) {
        .time-readout {
            display: none;
        }
    }

    @media (max-width: 768px) {
        /* Collection mode: sleek compact mini strip docked above bottom nav */
        .playback-pane.mode-collection {
            height: var(--mobile-mini-bar-height);
            border-top: 1px solid var(--border-subtle);
            background: var(--bg-elevated);
        }

        .playback-pane.mode-collection .wavy-wrap,
        .playback-pane.mode-collection .controls-row {
            display: none;
        }

        .playback-pane.mode-collection .mobile-mini-strip {
            display: flex;
            align-items: center;
            height: 100%;
            width: 100%;
            position: relative;
            padding: 0 6px 0 10px;
            gap: 4px;
        }

        .mini-progress-track {
            position: absolute;
            top: 0;
            left: 0;
            right: 0;
            height: 2.5px;
            background: var(--border-subtle);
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
            gap: 10px;
            text-align: left;
            padding: 4px 4px 4px 0;
        }

        .mini-cover {
            width: 42px;
            height: 42px;
            flex-shrink: 0;
        }

        .mini-meta {
            flex: 1;
            min-width: 0;
            display: flex;
            flex-direction: column;
            gap: 1px;
        }

        .mini-title {
            font-size: 13.5px;
            font-weight: 500;
            color: var(--text-primary);
        }

        .mini-artist {
            font-size: 12px;
            color: var(--text-secondary);
        }

        .mini-controls {
            display: flex;
            align-items: center;
            gap: 2px;
            flex-shrink: 0;
        }

        .mini-ctrl-btn {
            width: 44px;
            height: 44px;
            border-radius: 50%;
            display: grid;
            place-items: center;
            color: var(--text-primary);
        }

        .mini-ctrl-btn.primary {
            color: var(--accent-text);
        }

        .mini-ctrl-btn:active:not(:disabled) {
            transform: scale(0.88);
        }

        /* Now Playing mode: spacious thumb-friendly transport bar */
        .playback-pane.mode-np {
            height: auto;
            padding: 6px 16px calc(16px + var(--safe-bottom));
            gap: 8px;
        }

        .playback-pane.mode-np .mobile-np-times {
            display: flex;
            align-items: center;
            justify-content: space-between;
            font-size: 11.5px;
            color: var(--text-secondary);
            padding: 0 2px;
        }

        .playback-pane.mode-np .controls-row {
            display: flex;
            justify-content: center;
            padding: 4px 0 0;
        }

        .playback-pane.mode-np .zone-left,
        .playback-pane.mode-np .zone-right {
            display: none;
        }

        .playback-pane.mode-np .zone-center {
            width: 100%;
            justify-content: space-between;
            max-width: 340px;
            gap: 8px;
        }

        .playback-pane.mode-np .zone-center :global(.ctrl-btn) {
            width: 46px;
            height: 46px;
        }

        .playback-pane.mode-np .play-btn {
            width: 58px;
            height: 58px;
        }
    }
</style>
