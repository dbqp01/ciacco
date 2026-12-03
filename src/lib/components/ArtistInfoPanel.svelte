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

<div class="artist-info-panel">
    {#if loading}
        <div class="state-box">
            <div class="spinner"></div>
            <p>Loading artist information for {artistName}…</p>
        </div>
    {:else if artistInfo}
        <div class="artist-header">
            <div class="artist-avatar">
                {#if artistInfo.imageUrl && !heroImgFailed}
                    <img
                        src={artistInfo.imageUrl}
                        alt={artistInfo.name}
                        onerror={() => {
                            heroImgFailed = true;
                        }}
                    />
                {:else}
                    <UserRound size={42} strokeWidth={1.5} />
                {/if}
            </div>
            <div class="artist-heading">
                <h2>{artistInfo.name || artistName}</h2>
                <p class="local-stats">
                    {localAlbumCount} album{localAlbumCount === 1 ? '' : 's'} · {localTrackCount} track{localTrackCount === 1 ? '' : 's'} in your library
                </p>
                <div class="header-links">
                    {#if artistInfo.url}
                        <button
                            class="ext-btn accent-transition"
                            onclick={() => void openExternalUrl(artistInfo.url)}
                        >
                            <span>View Artist Profile</span>
                            <ExternalLink size={13} />
                        </button>
                    {/if}
                    <button class="subtle-btn" onclick={onRefresh} title="Refresh artist info">
                        <RefreshCw size={13} />
                        <span>Refresh</span>
                    </button>
                </div>
            </div>
        </div>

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
                                    <img src={sim.imageUrl} alt={sim.name} loading="lazy" />
                                {:else}
                                    <UserRound size={24} strokeWidth={1.5} />
                                {/if}
                            </div>
                            <span class="sim-name truncate">{sim.name}</span>
                        </button>
                    {/each}
                </div>
            </section>
        {/if}
    {:else}
        <div class="state-box">
            <UserRound size={38} strokeWidth={1.4} />
            <h3>{artistName || 'Unknown Artist'}</h3>
            <p>
                {localAlbumCount} album{localAlbumCount === 1 ? '' : 's'} · {localTrackCount} track{localTrackCount === 1 ? '' : 's'} in your library
            </p>
            <button class="subtle-btn" onclick={onRefresh}>
                <RefreshCw size={13} />
                <span>Fetch Artist Info</span>
            </button>
        </div>
    {/if}
</div>

<style>
    .artist-info-panel {
        height: 100%;
        width: 100%;
        overflow-y: auto;
        padding: 24px 32px 32px;
        display: flex;
        flex-direction: column;
        gap: 24px;
        max-width: 860px;
        margin: 0 auto;
    }

    .artist-header {
        display: flex;
        align-items: center;
        gap: 20px;
    }

    .artist-avatar {
        width: 104px;
        height: 104px;
        border-radius: 50%;
        overflow: hidden;
        flex-shrink: 0;
        background: var(--bg-elevated);
        border: 2px solid var(--border-subtle);
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }

    .artist-avatar img {
        width: 100%;
        height: 100%;
        object-fit: cover;
    }

    .artist-heading {
        display: flex;
        flex-direction: column;
        gap: 6px;
        min-width: 0;
    }

    h2 {
        font-size: 24px;
        font-weight: 700;
        letter-spacing: -0.02em;
    }

    .local-stats {
        font-size: 13px;
        color: var(--text-secondary);
    }

    .header-links {
        display: flex;
        align-items: center;
        gap: 8px;
        margin-top: 4px;
    }

    .ext-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 6px 12px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: #ffffff;
        font-size: 12.5px;
        font-weight: 500;
    }

    .ext-btn:hover {
        background: var(--accent-color-hover);
    }

    .subtle-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 6px 12px;
        border-radius: var(--radius-sm);
        background: var(--bg-elevated);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
        font-size: 12.5px;
    }

    .subtle-btn:hover {
        color: var(--text-primary);
        border-color: var(--border-strong);
    }

    h3 {
        font-size: 13px;
        text-transform: uppercase;
        letter-spacing: 0.06em;
        color: var(--text-muted);
        margin-bottom: 10px;
    }

    .bio-text {
        font-size: 14px;
        line-height: 1.7;
        color: var(--text-primary);
        white-space: pre-line;
    }

    .bio-fallback {
        font-size: 13.5px;
        line-height: 1.6;
        color: var(--text-secondary);
        padding: 14px 16px;
        border-radius: var(--radius-md);
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
    }

    .similar-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
        gap: 12px;
    }

    .similar-card {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        padding: 12px 10px;
        border-radius: var(--radius-md);
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
    }

    .similar-card:hover {
        background: var(--bg-hover);
        border-color: var(--accent-color);
        transform: translateY(-2px);
    }

    .sim-avatar {
        width: 64px;
        height: 64px;
        border-radius: 50%;
        overflow: hidden;
        background: var(--bg-elevated);
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }

    .sim-avatar img {
        width: 100%;
        height: 100%;
        object-fit: cover;
    }

    .sim-name {
        font-size: 12.5px;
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
</style>
