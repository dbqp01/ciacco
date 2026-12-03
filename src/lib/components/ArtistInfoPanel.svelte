<script lang="ts">
    import { ExternalLink, RefreshCw, UserRound } from 'lucide-svelte';
    import { openExternalUrl } from '../api';
    import type { ArtistInfo } from '../types';

    interface Props {
        artistName: string;
        artistInfo: ArtistInfo | null;
        loading: boolean;
        localAlbumCount: number;
        localTrackCount: number;
        onRefresh: () => void;
    }

    let {
        artistName,
        artistInfo,
        loading,
        localAlbumCount,
        localTrackCount,
        onRefresh,
    }: Props = $props();

    let heroImgFailed = $state(false);

    $effect(() => {
        void artistInfo?.imageUrl;
        heroImgFailed = false;
    });
</script>

<div class="np-artist-info">
    {#if loading}
        <div class="state-box">
            <div class="spinner"></div>
            <p>Loading artist information for {artistName}…</p>
        </div>
    {:else if artistInfo}
        <div class="artist-layout">
            <!-- Left column: Large rounded artist photo + real artist name (Dopamine style) -->
            <div class="artist-left">
                <div class="artist-picture">
                    {#if artistInfo.imageUrl && !heroImgFailed}
                        <img
                            src={artistInfo.imageUrl}
                            alt={artistInfo.name || artistName}
                            draggable="false"
                            onerror={() => {
                                heroImgFailed = true;
                            }}
                        />
                    {:else}
                        <div class="picture-placeholder">
                            <UserRound size={64} strokeWidth={1.3} />
                        </div>
                    {/if}
                </div>

                <h2 class="artist-name">{artistInfo.name || artistName || 'Unknown Artist'}</h2>
                <p class="local-stats">
                    {localAlbumCount} album{localAlbumCount === 1 ? '' : 's'} · {localTrackCount} track{localTrackCount === 1 ? '' : 's'} in library
                </p>

                <div class="left-actions">
                    {#if artistInfo.url}
                        <button
                            class="ext-btn accent-transition"
                            onclick={() => void openExternalUrl(artistInfo.url)}
                        >
                            <span>Artist Profile</span>
                            <ExternalLink size={13} />
                        </button>
                    {/if}
                    <button class="subtle-btn" onclick={onRefresh} title="Refresh artist info">
                        <RefreshCw size={13} />
                    </button>
                </div>
            </div>

            <!-- Right column: Biography (or fallback) + Similar Artists ALWAYS shown -->
            <div class="artist-right">
                <section class="bio-section">
                    <h3>Biography</h3>
                    {#if artistInfo.biography.trim().length > 0}
                        <p class="bio-text">{artistInfo.biography}</p>
                    {:else}
                        <p class="bio-fallback">
                            No biography available for <strong>{artistInfo.name || artistName}</strong>.
                            You have {localTrackCount} track{localTrackCount === 1 ? '' : 's'} across
                            {localAlbumCount} album{localAlbumCount === 1 ? '' : 's'} in your collection.
                        </p>
                    {/if}
                </section>

                {#if artistInfo.similarArtists.length > 0}
                    <section class="similar-section">
                        <h3>Similar Artists</h3>
                        <div class="similar-grid">
                            {#each artistInfo.similarArtists as sim (sim.name)}
                                <button
                                    class="similar-card"
                                    onclick={() => {
                                        if (sim.url) void openExternalUrl(sim.url);
                                    }}
                                >
                                    <div class="sim-avatar">
                                        {#if sim.imageUrl}
                                            <img
                                                src={sim.imageUrl}
                                                alt={sim.name}
                                                loading="lazy"
                                                draggable="false"
                                            />
                                        {:else}
                                            <UserRound size={24} strokeWidth={1.4} />
                                        {/if}
                                    </div>
                                    <span class="sim-name truncate">{sim.name}</span>
                                </button>
                            {/each}
                        </div>
                    </section>
                {/if}
            </div>
        </div>
    {:else}
        <div class="state-box">
            <UserRound size={42} strokeWidth={1.3} />
            <h2>{artistName || 'Unknown Artist'}</h2>
            <p class="local-stats">
                {localAlbumCount} album{localAlbumCount === 1 ? '' : 's'} · {localTrackCount} track{localTrackCount === 1 ? '' : 's'} in your library
            </p>
            <button class="subtle-btn text-btn" onclick={onRefresh}>
                <RefreshCw size={13} />
                <span>Fetch Artist Info</span>
            </button>
        </div>
    {/if}
</div>

<style>
    .np-artist-info {
        height: 100%;
        width: 100%;
        padding: clamp(28px, 5vw, 72px) clamp(32px, 6vw, 96px) 28px;
        overflow: hidden;
        display: flex;
    }

    .artist-layout {
        display: flex;
        flex-direction: row;
        gap: 48px;
        width: 100%;
        height: 100%;
        max-width: 1120px;
        margin: 0 auto;
        min-height: 0;
    }

    .artist-left {
        --photo-size: clamp(180px, min(24vw, 38vh), 290px);
        flex: 0 0 var(--photo-size);
        width: var(--photo-size);
        display: flex;
        flex-direction: column;
        gap: 10px;
    }

    .artist-picture {
        width: var(--photo-size);
        height: var(--photo-size);
        border-radius: 12px;
        overflow: hidden;
        box-shadow: var(--picture-shadow-lg);
        background: var(--bg-cover);
    }

    .artist-picture img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        display: block;
    }

    .picture-placeholder {
        width: 100%;
        height: 100%;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        background: linear-gradient(135deg, var(--accent-soft), var(--bg-cover));
    }

    .artist-name {
        font-size: 28px;
        font-weight: 300;
        letter-spacing: -0.02em;
        line-height: 1.22;
        margin-top: 6px;
    }

    .local-stats {
        font-size: 12.5px;
        color: var(--text-secondary);
    }

    .left-actions {
        display: flex;
        align-items: center;
        gap: 8px;
        margin-top: 4px;
    }

    .ext-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 6px 13px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12.5px;
        font-weight: 500;
    }

    .ext-btn:hover {
        background: var(--accent-color-hover);
    }

    .subtle-btn {
        height: 30px;
        min-width: 30px;
        padding: 0 8px;
        border-radius: var(--radius-sm);
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 6px;
        background: var(--bg-hover);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
        font-size: 12.5px;
    }

    .subtle-btn:hover {
        color: var(--text-primary);
        border-color: var(--border-strong);
    }

    .artist-right {
        flex: 1;
        min-width: 0;
        overflow-y: auto;
        padding-right: 8px;
        display: flex;
        flex-direction: column;
        gap: 28px;
    }

    h3 {
        font-size: 12.5px;
        font-weight: 600;
        color: var(--text-muted);
        margin-bottom: 10px;
    }

    .bio-text {
        font-size: 14.5px;
        line-height: 1.75;
        color: var(--text-primary);
        white-space: pre-line;
    }

    .bio-fallback {
        font-size: 13.5px;
        line-height: 1.65;
        color: var(--text-secondary);
        padding: 14px 16px;
        border-radius: var(--radius-md);
        background: color-mix(in oklab, var(--bg-side-pane) 70%, transparent);
    }

    .similar-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(118px, 1fr));
        gap: 12px;
    }

    .similar-card {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        padding: 10px 8px;
        border-radius: var(--radius-md);
        background: color-mix(in oklab, var(--bg-side-pane) 60%, transparent);
    }

    .similar-card:hover {
        background: var(--bg-hover);
        transform: translateY(-2px);
    }

    .sim-avatar {
        width: 68px;
        height: 68px;
        border-radius: 8px;
        overflow: hidden;
        background: var(--bg-elevated);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        box-shadow: var(--picture-shadow);
    }

    .sim-avatar img {
        width: 100%;
        height: 100%;
        object-fit: cover;
    }

    .sim-name {
        font-size: 12px;
        font-weight: 500;
        max-width: 100%;
    }

    .state-box {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 10px;
        color: var(--text-secondary);
        text-align: center;
    }

    .spinner {
        width: 24px;
        height: 24px;
        border-radius: 50%;
        border: 2px solid var(--border-strong);
        border-top-color: var(--accent-color);
        animation: spin 0.8s linear infinite;
    }

    @keyframes spin {
        to {
            transform: rotate(360deg);
        }
    }

    @media (max-width: 820px) {
        .np-artist-info {
            padding: 24px 28px;
        }
        .artist-layout {
            gap: 28px;
        }
    }

    @media (max-width: 768px) {
        .np-artist-info {
            padding: 12px 16px 20px;
            overflow-y: auto;
        }

        .artist-layout {
            flex-direction: column;
            height: auto;
            gap: 20px;
        }

        .artist-left {
            --photo-size: 132px;
            flex: none;
            width: 100%;
            align-items: center;
            text-align: center;
        }

        .artist-name {
            font-size: 22px;
        }

        .left-actions {
            justify-content: center;
        }

        .ext-btn,
        .subtle-btn {
            min-height: 40px;
        }

        .artist-right {
            overflow-y: visible;
            padding-right: 0;
            gap: 22px;
        }

        .similar-grid {
            grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
            gap: 10px;
        }
    }
</style>
