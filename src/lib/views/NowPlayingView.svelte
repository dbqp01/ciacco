<script lang="ts">
    import { AudioLines, Disc3, Heart, Mic2, Sparkles, Star } from 'lucide-svelte';
    import { formatDuration, formatTrackArtist, resolveArtworkUrl } from '../api';
    import ArtistInfoPanel from '../components/ArtistInfoPanel.svelte';
    import CoverArt from '../components/CoverArt.svelte';
    import SyncedLyrics from '../components/SyncedLyrics.svelte';
    import VisualizerCanvas from '../components/VisualizerCanvas.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { NowPlayingTab } from '../types';

    let track = $derived(appStore.playback.currentTrack);
    let isPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);
    let primaryArtist = $derived(track ? track.artists[0] ?? track.albumArtists[0] ?? '' : '');
    let bgArtUrl = $derived(resolveArtworkUrl(track?.artworkId));

    let localArtistStats = $derived.by(() => {
        if (!primaryArtist) return { albums: 0, tracks: 0 };
        const matched = appStore.artists.find(
            (a) => a.name.toLowerCase() === primaryArtist.toLowerCase(),
        );
        return {
            albums: matched?.albumCount ?? 0,
            tracks: matched?.trackCount ?? 0,
        };
    });

    const tabs: { id: NowPlayingTab; label: string }[] = [
        { id: 'cover', label: 'Cover' },
        { id: 'lyrics', label: 'Synced Lyrics' },
        { id: 'artist', label: 'Artist Info' },
        { id: 'visualizer', label: 'Visualizer' },
    ];
</script>

<section class="now-playing">
    {#if bgArtUrl}
        <div class="ambient-bg" style="background-image: url('{bgArtUrl}')"></div>
    {/if}
    <div class="ambient-scrim"></div>

    <div class="np-content">
        <div class="tab-bar">
            {#each tabs as tab (tab.id)}
                {#if tab.id !== 'visualizer' || appStore.settings.showVisualizer}
                    <button
                        class="tab-btn accent-transition"
                        class:active={appStore.nowPlayingTab === tab.id}
                        onclick={() => {
                            appStore.nowPlayingTab = tab.id;
                        }}
                    >
                        {#if tab.id === 'cover'}
                            <Disc3 size={15} />
                        {:else if tab.id === 'lyrics'}
                            <Sparkles size={15} />
                        {:else if tab.id === 'artist'}
                            <Mic2 size={15} />
                        {:else}
                            <AudioLines size={15} />
                        {/if}
                        <span>{tab.label}</span>
                    </button>
                {/if}
            {/each}
        </div>

        <div class="tab-body">
            {#if !track}
                <div class="empty-np">
                    <Disc3 size={56} strokeWidth={1.3} />
                    <h2>Nothing Playing</h2>
                    <p>Choose an album, artist, or track from your library to start listening.</p>
                </div>
            {:else if appStore.nowPlayingTab === 'cover'}
                <div class="cover-stage">
                    <div class="cover-card">
                        <CoverArt
                            artworkId={track.artworkId}
                            alt={track.albumTitle}
                            size={296}
                            rounded="lg"
                            className="hero-cover"
                        />
                    </div>
                    <div class="track-details">
                        <div class="title-row">
                            <h1>{track.title || track.fileName}</h1>
                            <button
                                class="love-btn"
                                class:loved={track.love === 1}
                                aria-label="Toggle love"
                                onclick={() => void appStore.toggleTrackLove(track)}
                            >
                                <Heart
                                    size={20}
                                    fill={track.love === 1 ? 'currentColor' : 'none'}
                                />
                            </button>
                        </div>
                        <p class="artist">{formatTrackArtist(track)}</p>
                        <p class="album">
                            {track.albumTitle || 'Unknown Album'}
                            {#if track.year > 0}
                                · {track.year}
                            {/if}
                        </p>

                        <div class="rating-row" aria-label="Track rating">
                            {#each [1, 2, 3, 4, 5] as star (star)}
                                {@const filled = track.rating >= star * 2}
                                <button
                                    class="star-btn"
                                    class:filled
                                    title={`Rate ${star} star${star === 1 ? '' : 's'}`}
                                    onclick={() =>
                                        void appStore.setTrackRatingValue(
                                            track,
                                            track.rating === star * 2 ? 0 : star * 2,
                                        )}
                                >
                                    <Star size={16} fill={filled ? 'currentColor' : 'none'} />
                                </button>
                            {/each}
                        </div>

                        <div class="tech-pills">
                            {#if track.mimeType}
                                <span class="pill">{track.mimeType.replace('audio/', '').toUpperCase()}</span>
                            {/if}
                            {#if track.bitRate > 0}
                                <span class="pill">{track.bitRate} kbps</span>
                            {/if}
                            {#if track.sampleRate > 0}
                                <span class="pill">{(track.sampleRate / 1000).toFixed(1)} kHz</span>
                            {/if}
                            <span class="pill">{formatDuration(track.durationMs)}</span>
                        </div>
                    </div>
                </div>
            {:else if appStore.nowPlayingTab === 'lyrics'}
                <SyncedLyrics
                    lyrics={appStore.lyrics}
                    loading={appStore.lyricsLoading}
                    positionMs={appStore.playback.positionMs}
                    onSeek={(ms) => void appStore.seek(ms)}
                    onRefresh={() => void appStore.fetchLyricsForTrack(track, true)}
                />
            {:else if appStore.nowPlayingTab === 'artist'}
                <ArtistInfoPanel
                    artistName={primaryArtist}
                    artistInfo={appStore.artistInfo}
                    loading={appStore.artistInfoLoading}
                    localAlbumCount={localArtistStats.albums}
                    localTrackCount={localArtistStats.tracks}
                    onRefresh={() => void appStore.fetchArtistInfo(primaryArtist, true)}
                />
            {:else}
                <VisualizerCanvas
                    active={appStore.activeSection === 'now-playing' &&
                        appStore.nowPlayingTab === 'visualizer'}
                    {isPlaying}
                />
            {/if}
        </div>
    </div>
</section>

<style>
    .now-playing {
        position: relative;
        height: 100%;
        width: 100%;
        overflow: hidden;
        display: flex;
        flex-direction: column;
    }

    .ambient-bg {
        position: absolute;
        inset: -40px;
        background-size: cover;
        background-position: center;
        filter: blur(52px) saturate(1.3);
        opacity: 0.22;
        pointer-events: none;
        transform: scale(1.1);
    }

    .ambient-scrim {
        position: absolute;
        inset: 0;
        background: radial-gradient(
            circle at 50% 25%,
            var(--accent-color-subtle),
            var(--bg-primary) 72%
        );
        opacity: 0.85;
        pointer-events: none;
    }

    .np-content {
        position: relative;
        z-index: 1;
        display: flex;
        flex-direction: column;
        height: 100%;
        overflow: hidden;
    }

    .tab-bar {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 6px;
        padding: 14px 16px 10px;
        flex-shrink: 0;
    }

    .tab-btn {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        padding: 7px 14px;
        border-radius: 999px;
        color: var(--text-secondary);
        font-size: 13px;
        font-weight: 500;
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
    }

    .tab-btn:hover {
        color: var(--text-primary);
        border-color: var(--border-strong);
    }

    .tab-btn.active {
        background: var(--accent-color);
        border-color: var(--accent-color);
        color: #ffffff;
        box-shadow: 0 4px 16px var(--accent-color-muted);
    }

    .tab-body {
        flex: 1;
        min-height: 0;
        overflow: hidden;
        display: flex;
    }

    .cover-stage {
        flex: 1;
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 44px;
        padding: 24px 40px;
        flex-wrap: wrap;
        overflow-y: auto;
    }

    .cover-card :global(.hero-cover) {
        box-shadow: var(--shadow-lg);
    }

    .track-details {
        max-width: 420px;
        min-width: 240px;
        display: flex;
        flex-direction: column;
        gap: 8px;
    }

    .title-row {
        display: flex;
        align-items: flex-start;
        gap: 12px;
    }

    h1 {
        font-size: 26px;
        font-weight: 700;
        letter-spacing: -0.025em;
        line-height: 1.2;
        flex: 1;
    }

    .love-btn {
        width: 36px;
        height: 36px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        flex-shrink: 0;
    }

    .love-btn:hover {
        background: var(--bg-hover);
    }

    .love-btn.loved {
        color: #f43f5e;
    }

    .artist {
        font-size: 16px;
        font-weight: 500;
        color: var(--accent-color);
    }

    .album {
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    .rating-row {
        display: flex;
        align-items: center;
        gap: 4px;
        margin-top: 6px;
    }

    .star-btn {
        padding: 3px;
        color: var(--text-muted);
    }

    .star-btn.filled,
    .star-btn:hover {
        color: #f59e0b;
    }

    .tech-pills {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        margin-top: 10px;
    }

    .pill {
        font-size: 11px;
        font-weight: 600;
        color: var(--text-secondary);
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
        padding: 3px 9px;
        border-radius: 999px;
    }

    .empty-np {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 10px;
        color: var(--text-muted);
        text-align: center;
        padding: 32px;
    }

    .empty-np h2 {
        color: var(--text-primary);
        font-size: 18px;
    }
</style>
