<script lang="ts">
    import { ExternalLink, RefreshCw, UserRound } from 'lucide-svelte';
    import { openExternalUrl, resolveArtworkUrl } from '../api';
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
    // The local cache copy outlives the remote URL and needs no network at display time.
    let heroSrc = $derived(resolveArtworkUrl(artistInfo?.imagePath || artistInfo?.imageUrl));

    $effect(() => {
        void heroSrc;
        heroImgFailed = false;
    });
</script>

<div class="np-artist-info">
    {#if loading}
        <div class="state-box">
            <div class="spinner"></div>
            <p>Cargando información de {artistName}…</p>
        </div>
    {:else if artistInfo}
        <div class="artist-layout">
            <!-- Left column: Large rounded artist photo + real artist name (Ciacco style) -->
            <div class="artist-left">
                <div class="artist-picture">
                    {#if heroSrc && !heroImgFailed}
                        <img
                            src={heroSrc}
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

                <div class="artist-meta">
                <h2 class="artist-name">{artistInfo.name || artistName || 'Artista desconocido'}</h2>
                <p class="local-stats tabular-num">
                    <span>{localAlbumCount} {localAlbumCount === 1 ? 'álbum' : 'álbumes'}</span>
                    <span>{localTrackCount} {localTrackCount === 1 ? 'canción' : 'canciones'} en tu biblioteca</span>
                </p>

                <div class="left-actions">
                    {#if artistInfo.url}
                        <button
                            class="ext-btn accent-transition"
                            onclick={() => void openExternalUrl(artistInfo.url)}
                        >
                            <span>Perfil del artista</span>
                            <ExternalLink size={13} />
                        </button>
                    {/if}
                    <button class="subtle-btn" onclick={onRefresh} title="Actualizar información del artista" aria-label="Actualizar información del artista">
                        <RefreshCw size={13} />
                    </button>
                </div>
                </div>
            </div>

            <!-- Right column: Biography (or fallback) + Similar Artists ALWAYS shown -->
            <div class="artist-right">
                <section class="bio-section">
                    <h3>Biografía</h3>
                    {#if artistInfo.biography.trim().length > 0}
                        <p class="bio-text">{artistInfo.biography}</p>
                    {:else}
                        <p class="bio-fallback">
                            No hay biografía de <strong>{artistInfo.name || artistName}</strong>.
                            Tienes {localTrackCount} {localTrackCount === 1 ? 'canción' : 'canciones'} en
                            {localAlbumCount} {localAlbumCount === 1 ? 'álbum' : 'álbumes'} de tu colección.
                        </p>
                    {/if}
                </section>

                {#if artistInfo.similarArtists.length > 0}
                    <section class="similar-section">
                        <h3>Artistas similares</h3>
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
            <h2>{artistName || 'Artista desconocido'}</h2>
            <p class="local-stats tabular-num">
                <span>{localAlbumCount} {localAlbumCount === 1 ? 'álbum' : 'álbumes'}</span>
                <span>{localTrackCount} {localTrackCount === 1 ? 'canción' : 'canciones'} en tu biblioteca</span>
            </p>
            <button class="subtle-btn text-btn" onclick={onRefresh}>
                <RefreshCw size={13} />
                <span>Buscar información del artista</span>
            </button>
        </div>
    {/if}
</div>

<style>
    /* One column: sits in the Now Playing side pane (wide) or below the lyrics (narrow). */
    .np-artist-info {
        max-height: 100%;
        width: 100%;
        overflow-y: auto;
        display: flex;
        scrollbar-width: thin;
    }

    .artist-layout {
        display: flex;
        flex-direction: column;
        gap: 28px;
        width: 100%;
        min-width: 0;
        padding-bottom: 12px;
    }

    /* Flex, not grid: a % width inside an auto grid track resolved cyclically and blew the header up. */
    .artist-left {
        display: flex;
        align-items: center;
        gap: 18px;
        min-width: 0;
    }

    .artist-meta {
        display: flex;
        flex-direction: column;
        gap: 6px;
        min-width: 0;
        flex: 1;
    }

    .artist-picture {
        flex: none;
        width: 112px;
        height: 112px;
        border-radius: var(--radius-lg);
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
        font-size: 24px;
        font-weight: 600;
        letter-spacing: -0.02em;
        line-height: 1.2;
        color: var(--text-primary);
        overflow-wrap: break-word;
        min-width: 0;
    }

    .local-stats {
        display: flex;
        flex-wrap: wrap;
        column-gap: 14px;
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    .left-actions {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
        gap: 8px;
        margin-top: 6px;
    }

    .ext-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        min-height: 36px;
        padding: 0 14px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 13.5px;
        font-weight: 500;
        transition: background-color var(--dur-fast) var(--ease-out-quart);
    }

    .ext-btn:hover {
        background: var(--accent-color-hover);
    }

    .subtle-btn {
        min-height: 36px;
        min-width: 36px;
        padding: 0 10px;
        border-radius: 999px;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 6px;
        background: color-mix(in oklab, var(--bg-elevated) 60%, transparent);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
        font-size: 13.5px;
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            border-color var(--dur-fast) var(--ease-out-quart);
    }

    .subtle-btn:hover {
        color: var(--text-primary);
        border-color: var(--border-strong);
    }

    .artist-right {
        display: flex;
        flex-direction: column;
        gap: 28px;
        min-width: 0;
    }

    h3 {
        font-size: 15px;
        font-weight: 600;
        color: var(--text-primary);
        margin-bottom: 10px;
    }

    .bio-text {
        font-size: 15px;
        line-height: 1.7;
        color: var(--text-primary);
        white-space: pre-line;
        max-width: 68ch;
    }

    .bio-fallback {
        font-size: 13.5px;
        line-height: 1.65;
        color: var(--text-secondary);
    }

    .similar-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
        gap: 8px;
    }

    .similar-card {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        padding: 10px 6px;
        border-radius: var(--radius-md);
        min-width: 0;
        transition:
            background-color var(--dur-fast) var(--ease-out-quart),
            transform 260ms var(--ease-spring);
    }

    .similar-card:hover {
        background: var(--bg-hover);
        transform: translateY(-2px);
    }

    .sim-avatar {
        width: 72px;
        height: 72px;
        border-radius: 50%;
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
        color: var(--text-primary);
    }

    .state-box {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 10px;
        padding: 24px 0;
        color: var(--text-secondary);
        text-align: center;
    }

    .state-box h2 {
        font-size: 20px;
        font-weight: 600;
        color: var(--text-primary);
    }

    .state-box .local-stats {
        justify-content: center;
    }

    .spinner {
        width: 24px;
        height: 24px;
        border-radius: 50%;
        border: 2px solid var(--border-strong);
        border-top-color: var(--accent-text);
        animation: spin 0.8s linear infinite;
    }

    @keyframes spin {
        to {
            transform: rotate(360deg);
        }
    }

    @media (max-width: 768px) {
        .ext-btn,
        .subtle-btn {
            min-height: 44px;
        }

        .subtle-btn {
            min-width: 44px;
        }
    }
</style>
