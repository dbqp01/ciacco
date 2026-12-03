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
    let artistNames = $derived(
        track ? (track.artists.length > 0 ? track.artists : track.albumArtists) : [],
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
        <!-- Mobile floating mini bar (<= 768px only) -->
        <div class="mobile-mini-strip">
            <button
                class="mini-strip-main"
                aria-label="Open Now Playing"
                onclick={() => appStore.openNowPlaying()}
            >
                <div class="mini-cover">
                    <CoverArt
                        artworkId={track?.artworkId ?? null}
                        alt={track?.albumTitle || track?.title || 'Nothing playing'}
                        size={40}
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
                        <Pause size={18} fill="currentColor" />
                    {:else}
                        <Play size={18} fill="currentColor" class="play-nudge" />
                    {/if}
                </button>
                <button
                    class="mini-ctrl-btn"
                    aria-label="Next track"
                    disabled={!track}
                    onclick={() => void appStore.nextTrack(true)}
                >
                    <SkipForward size={20} fill="currentColor" />
                </button>
            </div>
            <div class="mini-progress-track" aria-hidden="true">
                <div class="mini-progress-fill" style="transform: scaleX({progressRatio});"></div>
            </div>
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
                    class="cover-btn"
                    aria-label="Open Now Playing"
                    onclick={() => appStore.openNowPlaying()}
                >
                    {#key track.id}
                        <div class="cover-crossfade-slot dp-cover-crossfade">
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
                        class="icon-btn love-btn {track.love === 1 ? 'loved' : ''}"
                        aria-label={track.love === 1 ? 'Remove from loved' : 'Love track'}
                        onclick={() => void appStore.toggleTrackLove(track)}
                    >
                        <Heart size={16} fill={track.love === 1 ? 'currentColor' : 'none'} />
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

        <!-- Center zone: transport above, seek row below -->
        <div class="zone-center">
            <div class="transport">
                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="ctrl-btn toggle {appStore.playback.isShuffled ? 'active' : ''}"
                        aria-label="Toggle shuffle"
                        aria-pressed={appStore.playback.isShuffled}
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

                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="ctrl-btn"
                        aria-label="Previous track"
                        disabled={!track}
                        onclick={() => void appStore.prevTrack()}
                    >
                        <SkipBack size={18} fill="currentColor" />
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
                        <SkipForward size={18} fill="currentColor" />
                    </Tooltip.Trigger>
                    <Tooltip.Portal>
                        <Tooltip.Content class="dopamine-tooltip" side="top" sideOffset={8}>
                            Next (Ctrl+→)
                        </Tooltip.Content>
                    </Tooltip.Portal>
                </Tooltip.Root>

                <Tooltip.Root>
                    <Tooltip.Trigger
                        class="ctrl-btn toggle {appStore.playback.loopMode !== 'none' ? 'active' : ''}"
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
            </div>

            <div class="seek-row tabular-num">
                <span class="time-pos">{formatDuration(appStore.playback.positionMs)}</span>
                <div class="seek-wave">
                    <WavyProgressBar
                        positionMs={appStore.playback.positionMs}
                        durationMs={appStore.playback.durationMs}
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
                        <div class="menu-caption">Sleep timer</div>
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
        /* Cover colour bleeds in from behind the artwork, fading into the footer surface */
        background:
            linear-gradient(
                90deg,
                color-mix(in srgb, var(--ambient) 80%, var(--bg-footer)) 0,
                color-mix(in srgb, var(--ambient) 28%, var(--bg-footer)) 22%,
                var(--bg-footer) 46%
            );
        border-top: 1px solid var(--border-subtle);
        flex-shrink: 0;
        position: relative;
        z-index: 30;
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
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart);
    }

    .np-strip :global(.np-icon-btn:hover) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .np-strip :global(.np-icon-btn.active) {
        color: var(--accent-text);
        background: var(--accent-color-subtle);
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
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart);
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
        font-size: 12px;
        font-weight: 600;
        line-height: 1;
    }

    .menu-caption {
        padding: 4px 10px 6px;
        font-size: 12px;
        font-weight: 500;
        color: var(--text-muted);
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
        /* Collection mode: floating ambient-tinted pill above the bottom nav */
        .playback-pane.mode-collection {
            height: var(--mobile-mini-bar-height);
            padding: 2px 8px 4px;
            background: transparent;
            border-top: 0;
        }

        .playback-pane.mode-collection .controls-row {
            display: none;
        }

        .playback-pane.mode-collection .mobile-mini-strip {
            display: flex;
            align-items: center;
            height: 100%;
            width: 100%;
            position: relative;
            padding: 0 2px 0 7px;
            gap: 2px;
            border-radius: var(--radius-lg);
            background: color-mix(in srgb, var(--ambient) 82%, var(--bg-elevated));
            border: 1px solid color-mix(in srgb, var(--text-primary) 8%, transparent);
            box-shadow: var(--shadow-md);
            overflow: hidden;
            transition: background-color var(--dur-med) var(--ease-out-quart);
        }

        .mini-progress-track {
            position: absolute;
            left: 10px;
            right: 10px;
            bottom: 0;
            height: 2px;
            border-radius: 999px;
            background: color-mix(in srgb, var(--text-primary) 14%, transparent);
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

        .mini-strip-main:active .mini-cover {
            transform: scale(0.94);
        }

        .mini-cover {
            width: 40px;
            height: 40px;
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
            gap: 1px;
        }

        .mini-title {
            font-size: 13.5px;
            font-weight: 600;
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
            transition:
                transform var(--dur-fast) var(--ease-out-quart),
                background-color var(--dur-fast) var(--ease-out-quart);
        }

        .mini-ctrl-btn.primary {
            background: var(--accent-color);
            color: var(--color-on-accent);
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
            width: 46px;
            height: 46px;
        }

        .playback-pane.mode-np .play-btn {
            width: 58px;
            height: 58px;
        }
    }
</style>
