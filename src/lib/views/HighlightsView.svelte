<script lang="ts">
    import { Play, Sparkles } from 'lucide-svelte';
    import { resolveArtworkUrl } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Album } from '../types';

    interface Entry {
        album: Album;
        plays: number;
    }

    // Legacy Dopamine's fixed 94 x 58 unit collage: twelve slots, alternating halves.
    const SLOTS = [
        { w: 24, t: 10, side: 'left', off: 'right', o: 0 },
        { w: 22, t: 25, side: 'right', off: 'left', o: 0 },
        { w: 20, t: 4, side: 'right', off: 'left', o: 0 },
        { w: 18, t: 35, side: 'left', off: 'right', o: 0 },
        { w: 16, t: 18, side: 'left', off: 'right', o: 25 },
        { w: 14, t: 25, side: 'right', off: 'left', o: 23 },
        { w: 12, t: 35, side: 'left', off: 'right', o: 19 },
        { w: 10, t: 14, side: 'right', off: 'left', o: 21 },
        { w: 9, t: 0, side: 'left', off: 'right', o: 0 },
        { w: 8, t: 48, side: 'right', off: 'left', o: 0 },
        { w: 7, t: 25, side: 'right', off: 'left', o: 38 },
        { w: 6, t: 28, side: 'left', off: 'right', o: 42 },
    ] as const;

    let entries = $derived.by<Entry[]>(() => {
        const plays = new Map<string, number>();
        for (const t of appStore.tracks) {
            if (!t.albumKey) continue;
            plays.set(t.albumKey, (plays.get(t.albumKey) ?? 0) + (t.playCount || 0));
        }
        return appStore.albums
            .map((album) => ({ album, plays: plays.get(album.albumKey) ?? 0 }))
            .sort((a, b) => b.plays - a.plays || b.album.dateAdded - a.album.dateAdded)
            .slice(0, SLOTS.length);
    });

    let leftTiles = $derived(
        entries.map((entry, i) => ({ entry, i, slot: SLOTS[i] })).filter((t) => t.slot.side === 'left'),
    );
    let rightTiles = $derived(
        entries.map((entry, i) => ({ entry, i, slot: SLOTS[i] })).filter((t) => t.slot.side === 'right'),
    );

    let currentAlbumKey = $derived(appStore.playback.currentTrack?.albumKey ?? null);
    let totalPlays = $derived(entries.reduce((sum, e) => sum + e.plays, 0));
    let backdropUrl = $derived(
        resolveArtworkUrl(
            appStore.playback.currentTrack?.artworkId ?? entries[0]?.album.artworkId ?? null,
        ),
    );

    function playAlbum(entry: Entry) {
        const list = appStore.tracksByAlbumKey.get(entry.album.albumKey) ?? [];
        if (list.length > 0) void appStore.playTracks(list, 0);
    }

    function artistLine(album: Album): string {
        return (album.artists.length > 0 ? album.artists : album.albumArtists).join(', ');
    }
</script>

<section class="highlights-view">
    {#if backdropUrl}
        <div
            class="hl-backdrop"
            style={`background-image:url("${backdropUrl.replace(/"/g, '\\"')}")`}
            aria-hidden="true"
        ></div>
    {/if}
    <div class="hl-scrim" aria-hidden="true"></div>

    <header class="hl-hero">
        <div class="hl-heading">
            <Sparkles size={17} />
            <h1>Highlights</h1>
        </div>
        <p class="hl-sub">
            {#if totalPlays > 0}
                Your twelve most-played albums — <span class="tabular-num"
                    >{totalPlays.toLocaleString()}</span
                > plays and counting.
            {:else}
                Your twelve albums, ready for their first play.
            {/if}
        </p>
    </header>

    {#if entries.length === 0}
        <div class="hl-empty">
            <Sparkles size={40} strokeWidth={1.2} />
            <h2>Nothing here yet</h2>
            <p>Play an album and it will rise into this cloud.</p>
        </div>
    {:else}
        <div class="hl-stage-wrap">
            <div class="hl-stage" aria-label="Most played albums">
                <div class="hl-half hl-left">
                    {#each leftTiles as { entry, i, slot } (entry.album.albumKey)}
                        <button
                            class="hl-tile"
                            class:on={entry.album.albumKey === currentAlbumKey}
                            style="--w:{slot.w};--t:{slot.t};--d:{i * 45}ms;{slot.off}:calc(var(--u) * {slot.o});"
                            aria-label={`Play ${entry.album.title} by ${artistLine(entry.album)}`}
                            onclick={() => playAlbum(entry)}
                        >
                            <span class="hl-art">
                                <CoverArt
                                    artworkId={entry.album.artworkId}
                                    alt={entry.album.title}
                                    rounded="md"
                                />
                            </span>
                            <span class="hl-veil">
                                <Play size={20} fill="currentColor" />
                                {#if entry.plays > 0}
                                    <b class="tabular-num">{entry.plays}</b>
                                {/if}
                            </span>
                        </button>
                    {/each}
                </div>
                <div class="hl-half hl-right">
                    {#each rightTiles as { entry, i, slot } (entry.album.albumKey)}
                        <button
                            class="hl-tile"
                            class:on={entry.album.albumKey === currentAlbumKey}
                            style="--w:{slot.w};--t:{slot.t};--d:{i * 45}ms;{slot.off}:calc(var(--u) * {slot.o});"
                            aria-label={`Play ${entry.album.title} by ${artistLine(entry.album)}`}
                            onclick={() => playAlbum(entry)}
                        >
                            <span class="hl-art">
                                <CoverArt
                                    artworkId={entry.album.artworkId}
                                    alt={entry.album.title}
                                    rounded="md"
                                />
                            </span>
                            <span class="hl-veil">
                                <Play size={20} fill="currentColor" />
                                {#if entry.plays > 0}
                                    <b class="tabular-num">{entry.plays}</b>
                                {/if}
                            </span>
                        </button>
                    {/each}
                </div>
            </div>
        </div>
    {/if}
</section>

<style>
    .highlights-view {
        position: relative;
        height: 100%;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        padding: 0 clamp(20px, 4vw, 48px);
    }

    /* Perf: blur a 48px box and scale it up; blurring a full-screen layer is costly on Android. */
    .hl-backdrop {
        position: absolute;
        left: 50%;
        top: 50%;
        width: 48px;
        height: 48px;
        background-position: center;
        background-size: cover;
        filter: blur(3px) saturate(1.25) brightness(0.42);
        opacity: 0.55;
        transform: translate(-50%, -50%) scale(44);
        animation: hl-drift 36s ease-in-out infinite alternate;
        pointer-events: none;
    }

    :global([data-theme='light']) .hl-backdrop {
        filter: blur(3px) saturate(1.1) brightness(1.06);
        opacity: 0.18;
    }

    @keyframes hl-drift {
        from {
            transform: translate(-50%, -50%) scale(44);
        }
        to {
            transform: translate(-48%, -52%) scale(48);
        }
    }

    .hl-scrim {
        position: absolute;
        inset: 0;
        background:
            linear-gradient(
                180deg,
                color-mix(in oklab, var(--bg-primary) 34%, transparent) 0%,
                color-mix(in oklab, var(--bg-primary) 66%, transparent) 58%,
                var(--bg-primary) 100%
            );
        pointer-events: none;
    }

    .hl-hero {
        position: relative;
        z-index: 1;
        padding-top: clamp(16px, 3vh, 30px);
        flex-shrink: 0;
    }

    .hl-heading {
        display: flex;
        align-items: center;
        gap: 9px;
    }

    .hl-heading :global(svg) {
        color: var(--accent-text);
    }

    h1 {
        font-size: 26px;
        font-weight: 300;
        letter-spacing: -0.02em;
        line-height: 1.15;
    }

    .hl-sub {
        margin-top: 5px;
        font-size: 12.5px;
        color: var(--text-secondary);
    }

    .hl-empty {
        position: relative;
        z-index: 1;
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 10px;
        text-align: center;
        color: var(--text-muted);
    }

    .hl-empty h2 {
        font-size: 20px;
        font-weight: 400;
        color: var(--text-primary);
    }

    .hl-empty p {
        font-size: 13px;
    }

    .hl-stage-wrap {
        position: relative;
        z-index: 1;
        flex: 1;
        min-height: 0;
        display: flex;
        align-items: center;
        justify-content: center;
        padding-bottom: clamp(6px, 2vh, 18px);
    }

    .hl-stage {
        --u: min(calc((100vh - 300px) * 0.015), calc((100vw - 170px) * 0.0085));
        display: flex;
        gap: var(--u);
        width: calc(94 * var(--u));
        height: calc(58 * var(--u));
        position: relative;
    }

    .hl-half {
        position: relative;
        height: 100%;
    }

    .hl-left {
        width: calc(48 * var(--u));
    }

    .hl-right {
        width: calc(45 * var(--u));
    }

    .hl-tile {
        position: absolute;
        aspect-ratio: 1;
        width: calc(var(--u) * var(--w));
        top: calc(var(--u) * var(--t));
        border-radius: 8px;
        overflow: hidden;
        opacity: 0;
        cursor: pointer;
        filter: drop-shadow(0 5px 10px rgba(0, 0, 0, 0.32));
        animation: hl-in 1.2s var(--ease-out-quart) both;
        animation-delay: var(--d);
        transition: filter 220ms var(--ease-out-quart);
    }

    .hl-tile:hover {
        filter: drop-shadow(0 10px 20px rgba(0, 0, 0, 0.46));
    }

    @keyframes hl-in {
        0% {
            opacity: 0;
            transform: scale(0.8);
        }
        50% {
            opacity: 1;
        }
        100% {
            opacity: 1;
            transform: scale(1);
        }
    }

    .hl-art {
        position: absolute;
        inset: 0;
        transition: transform 500ms var(--spring);
    }

    .hl-tile:hover .hl-art {
        transform: scale(1.05);
    }

    .hl-tile:active .hl-art {
        transform: scale(0.96);
    }

    .hl-veil {
        position: absolute;
        inset: 0;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 6px;
        background: rgba(0, 0, 0, 0.52);
        color: #fff;
        opacity: 0;
        transition: opacity 200ms var(--ease-out-quart);
    }

    .hl-tile:hover .hl-veil,
    .hl-tile:focus-visible .hl-veil {
        opacity: 1;
    }

    .hl-veil b {
        font-family: var(--font-mono);
        font-size: 13px;
        font-weight: 600;
    }

    .hl-tile.on {
        outline: 2px solid var(--accent-color);
        outline-offset: -2px;
    }

    .hl-tile.on .hl-veil b {
        color: var(--accent-text);
    }

    @media (max-width: 768px) {
        .highlights-view {
            padding: 0 12px;
        }

        .hl-hero {
            padding-top: 12px;
        }

        h1 {
            font-size: 21px;
        }

        .hl-stage {
            --u: calc(min((100vh - 330px) * 0.015, (100vw - 34px) * 0.0102));
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .hl-backdrop,
        .hl-tile {
            animation: none;
        }

        .hl-tile {
            opacity: 1;
        }
    }
</style>
