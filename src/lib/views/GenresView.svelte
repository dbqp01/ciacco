<script lang="ts">
    import { Play, Tag } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Genre, Track } from '../types';
    import TracksView from './TracksView.svelte';

    let genres = $derived(appStore.filteredGenres);

    let selectedGenre = $derived<Genre | null>(
        appStore.selectedGenreName
            ? appStore.genres.find((g) => g.name === appStore.selectedGenreName) ?? null
            : null,
    );

    let selectedGenreTracks = $derived<Track[]>(
        selectedGenre
            ? appStore.tracks.filter((t) => t.genres.includes(selectedGenre.name))
            : [],
    );

    function playGenre(genre: Genre) {
        const list = appStore.tracks.filter((t) => t.genres.includes(genre.name));
        if (list.length > 0) void appStore.playTracks(list, 0);
    }
</script>

{#if selectedGenre}
    <TracksView
        tracks={selectedGenreTracks}
        title={selectedGenre.name}
        subtitle={`${selectedGenre.albumCount} albums · ${selectedGenreTracks.length} tracks`}
        onBack={() => {
            appStore.selectedGenreName = null;
        }}
    />
{:else}
    <section class="genres-view">
        <div class="view-header">
            <h1>Genres</h1>
            <p class="sub">{genres.length} genre{genres.length === 1 ? '' : 's'}</p>
        </div>

        {#if genres.length === 0}
            <div class="empty">No genres indexed yet.</div>
        {:else}
            <div class="genre-grid">
                {#each genres as genre (genre.name)}
                    <div
                        class="genre-card"
                        role="button"
                        tabindex="0"
                        onclick={() => {
                            appStore.selectedGenreName = genre.name;
                        }}
                        ondblclick={() => playGenre(genre)}
                        onkeydown={(e) => {
                            if (e.key === 'Enter') appStore.selectedGenreName = genre.name;
                        }}
                    >
                        <div class="genre-icon">
                            <Tag size={18} />
                        </div>
                        <div class="genre-meta">
                            <div class="genre-name truncate">{genre.name}</div>
                            <div class="genre-sub">
                                {genre.albumCount} albums · {genre.trackCount} tracks
                            </div>
                        </div>
                        <button
                            class="play-mini accent-transition"
                            title={`Play ${genre.name}`}
                            aria-label={`Play ${genre.name}`}
                            onclick={(e) => {
                                e.stopPropagation();
                                playGenre(genre);
                            }}
                        >
                            <Play size={14} fill="currentColor" />
                        </button>
                    </div>
                {/each}
            </div>
        {/if}
    </section>
{/if}

<style>
    .genres-view {
        display: flex;
        flex-direction: column;
        height: 100%;
        padding: 18px 22px;
        overflow-y: auto;
    }

    .view-header {
        margin-bottom: 16px;
    }

    h1 {
        font-size: 20px;
        font-weight: 700;
        letter-spacing: -0.02em;
    }

    .sub {
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .genre-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
        gap: 12px;
    }

    .genre-card {
        display: flex;
        align-items: center;
        gap: 12px;
        padding: 14px;
        border-radius: var(--radius-md);
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
        cursor: pointer;
    }

    .genre-card:hover {
        background: var(--bg-hover);
        border-color: var(--accent-color);
    }

    .genre-icon {
        width: 38px;
        height: 38px;
        border-radius: var(--radius-sm);
        background: var(--accent-color-muted);
        color: var(--accent-color);
        display: grid;
        place-items: center;
        flex-shrink: 0;
    }

    .genre-meta {
        flex: 1;
        min-width: 0;
    }

    .genre-name {
        font-size: 14px;
        font-weight: 600;
    }

    .genre-sub {
        font-size: 12px;
        color: var(--text-muted);
    }

    .play-mini {
        width: 32px;
        height: 32px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        background: var(--bg-elevated);
    }

    .play-mini:hover {
        background: var(--accent-color);
        color: #ffffff;
    }

    .empty {
        flex: 1;
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }
</style>
