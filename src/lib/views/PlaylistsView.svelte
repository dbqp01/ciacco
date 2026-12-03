<script lang="ts">
    import { ArrowLeft, ChevronRight, ListMusic, MoreVertical, Play, Plus, Shuffle, Trash2, X } from 'lucide-svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import PlayingBars from '../components/PlayingBars.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { CustomPlaylist, Track } from '../types';

    let newPlaylistName = $state('');
    let trackPickerQuery = $state('');
    let showTrackPicker = $state(false);
    let mobileDetailOpen = $state(false);

    let selectedCustom = $derived<CustomPlaylist | null>(
        appStore.selectedPlaylistId
            ? appStore.customPlaylists.find((p) => p.id === appStore.selectedPlaylistId) ?? null
            : appStore.customPlaylists[0] ?? null,
    );

    let trackMap = $derived.by(() => {
        const m = new Map<number, Track>();
        for (const t of appStore.tracks) m.set(t.id, t);
        return m;
    });

    let selectedTracks = $derived<Track[]>(
        selectedCustom
            ? selectedCustom.trackIds
                  .map((id) => trackMap.get(id))
                  .filter((t): t is Track => t !== undefined)
            : [],
    );

    let pickerTracks = $derived.by(() => {
        const q = trackPickerQuery.trim().toLowerCase();
        const existing = new Set(selectedCustom?.trackIds ?? []);
        const filtered = appStore.tracks.filter((t) => {
            if (existing.has(t.id)) return false;
            if (!q) return true;
            return (
                t.title.toLowerCase().includes(q) ||
                formatTrackArtist(t).toLowerCase().includes(q) ||
                t.albumTitle.toLowerCase().includes(q)
            );
        });
        return filtered.slice(0, 60);
    });

    function handleCreate(e: Event) {
        e.preventDefault();
        if (!newPlaylistName.trim()) return;
        appStore.createCustomPlaylist(newPlaylistName);
        newPlaylistName = '';
    }

    function playShuffled() {
        if (selectedTracks.length === 0) return;
        const idx = Math.floor(Math.random() * selectedTracks.length);
        if (!appStore.playback.isShuffled) appStore.toggleShuffle();
        void appStore.playTracks(selectedTracks, idx);
    }
</script>

<section class="playlists-split" class:mobile-detail={mobileDetailOpen && Boolean(selectedCustom)}>
    <aside class="sidebar-col">
        <div class="pane-head">
            <span class="pane-count">{appStore.customPlaylists.length}</span>
            <span class="pane-title">Playlists</span>
        </div>

        <form class="create-form" onsubmit={handleCreate}>
            <input
                type="text"
                class="name-input"
                placeholder="New playlist name…"
                bind:value={newPlaylistName}
            />
            <button
                type="submit"
                class="create-btn accent-transition"
                title="Create playlist"
                disabled={!newPlaylistName.trim()}
            >
                <Plus size={15} />
            </button>
        </form>

        <div class="pl-list">
            {#each appStore.customPlaylists as pl (pl.id)}
                <div
                    class="pl-item"
                    class:active={selectedCustom?.id === pl.id}
                    role="button"
                    tabindex="0"
                    onclick={() => {
                        appStore.selectedPlaylistId = pl.id;
                        showTrackPicker = false;
                        mobileDetailOpen = true;
                    }}
                    ondblclick={() => {
                        const list = pl.trackIds
                            .map((id) => trackMap.get(id))
                            .filter((t): t is Track => t !== undefined);
                        if (list.length > 0) void appStore.playTracks(list, 0);
                    }}
                    onkeydown={(e) => {
                        if (e.key === 'Enter') {
                            appStore.selectedPlaylistId = pl.id;
                            mobileDetailOpen = true;
                        }
                    }}
                >
                    <ListMusic size={15} />
                    <div class="pl-meta">
                        <div class="pl-name truncate">{pl.name}</div>
                        <div class="pl-count">{pl.trackIds.length} tracks</div>
                    </div>
                    <button
                        class="del-btn"
                        title="Delete playlist"
                        aria-label={`Delete ${pl.name}`}
                        onclick={(e) => {
                            e.stopPropagation();
                            appStore.deleteCustomPlaylist(pl.id);
                        }}
                    >
                        <Trash2 size={13} />
                    </button>
                    <ChevronRight size={15} class="mobile-chevron" />
                </div>
            {/each}

            {#if appStore.backendPlaylists.length > 0}
                <div class="section-divider">Library Playlists</div>
                {#each appStore.backendPlaylists as bpl (bpl.path)}
                    <div class="pl-item readonly">
                        <ListMusic size={15} />
                        <div class="pl-meta">
                            <div class="pl-name truncate">{bpl.name}</div>
                            <div class="pl-count">{bpl.trackCount} tracks · {bpl.folderName}</div>
                        </div>
                    </div>
                {/each}
            {/if}
        </div>
    </aside>

    <div class="detail-col">
        {#if selectedCustom}
            <div class="mobile-back-bar">
                <button
                    class="mobile-back-btn"
                    onclick={() => {
                        mobileDetailOpen = false;
                    }}
                >
                    <ArrowLeft size={18} />
                    <span>Playlists</span>
                </button>
            </div>
            <div class="detail-header">
                <div>
                    <h2>{selectedCustom.name}</h2>
                    <p class="sub">
                        {selectedTracks.length} track{selectedTracks.length === 1 ? '' : 's'}
                    </p>
                </div>
                <div class="detail-actions">
                    <button
                        class="secondary-btn"
                        onclick={() => {
                            showTrackPicker = !showTrackPicker;
                        }}
                    >
                        <Plus size={13} />
                        <span>{showTrackPicker ? 'Done' : 'Add Tracks'}</span>
                    </button>
                    {#if selectedTracks.length > 0}
                        <button
                            class="play-btn accent-transition"
                            onclick={() => void appStore.playTracks(selectedTracks, 0)}
                        >
                            <Play size={13} fill="currentColor" />
                            <span>Play</span>
                        </button>
                        <button
                            class="shuffle-icon"
                            title="Shuffle playlist"
                            aria-label="Shuffle playlist"
                            onclick={playShuffled}
                        >
                            <Shuffle size={14} />
                        </button>
                    {/if}
                </div>
            </div>

            {#if showTrackPicker}
                <div class="picker-panel">
                    <input
                        type="text"
                        class="picker-search"
                        placeholder="Filter library tracks to add…"
                        bind:value={trackPickerQuery}
                    />
                    <div class="picker-list">
                        {#if pickerTracks.length === 0}
                            <div class="picker-empty">No matching tracks available to add.</div>
                        {:else}
                            {#each pickerTracks as track (track.id)}
                                <div class="picker-row">
                                    <CoverArt artworkId={track.artworkId} size={30} rounded="sm" />
                                    <div class="picker-meta">
                                        <div class="truncate">{track.title || track.fileName}</div>
                                        <div class="picker-sub truncate">
                                            {formatTrackArtist(track)} · {track.albumTitle}
                                        </div>
                                    </div>
                                    <button
                                        class="add-track-btn"
                                        onclick={() =>
                                            appStore.addTrackToCustomPlaylist(
                                                selectedCustom.id,
                                                track.id,
                                            )}
                                    >
                                        <Plus size={12} />
                                        <span>Add</span>
                                    </button>
                                </div>
                            {/each}
                        {/if}
                    </div>
                </div>
            {/if}

            {#if selectedTracks.length === 0}
                <div class="empty">
                    This playlist is empty. Click "Add Tracks" above or use the + icon in Tracks.
                </div>
            {:else}
                <div class="track-list">
                    {#each selectedTracks as track, i (`${track.id}-${i}`)}
                        {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
                        <div
                            class="track-row"
                            class:current={isCurrent}
                            role="button"
                            tabindex="0"
                            onclick={() => void appStore.playTracks(selectedTracks, i)}
                            oncontextmenu={(e) =>
                                appStore.openTrackContextMenu(e, track, selectedTracks)}
                            onkeydown={(e) => {
                                if (e.key === 'Enter') void appStore.playTracks(selectedTracks, i);
                            }}
                        >
                            <span class="num">
                                {#if isCurrent}
                                    <PlayingBars
                                        paused={!appStore.playback.isPlaying || appStore.playback.isPaused}
                                    />
                                {:else}
                                    {i + 1}
                                {/if}
                            </span>
                            <CoverArt artworkId={track.artworkId} size={32} rounded="sm" />
                            <div class="t-meta">
                                <div class="t-title truncate">{track.title || track.fileName}</div>
                                <div class="t-artist truncate">{formatTrackArtist(track)}</div>
                            </div>
                            <span class="t-dur">{formatDuration(track.durationMs)}</span>
                            <button
                                class="rm-btn"
                                title="Remove from playlist"
                                aria-label="Remove from playlist"
                                onclick={(e) => {
                                    e.stopPropagation();
                                    appStore.removeTrackFromCustomPlaylist(
                                        selectedCustom.id,
                                        track.id,
                                    );
                                }}
                            >
                                <X size={13} />
                            </button>
                            <button
                                class="mobile-more-btn"
                                aria-label="Track options"
                                onclick={(e) =>
                                    appStore.openTrackContextMenu(e, track, selectedTracks)}
                            >
                                <MoreVertical size={16} />
                            </button>
                        </div>
                    {/each}
                </div>
            {/if}
        {:else}
            <div class="empty">Create a playlist on the left to organize your favorite tracks.</div>
        {/if}
    </div>
</section>

<style>
    .playlists-split {
        display: grid;
        grid-template-columns: 260px 1fr;
        height: 100%;
        width: 100%;
        overflow: hidden;
    }

    .sidebar-col {
        background: var(--bg-side-pane);
        padding: 14px 10px;
        display: flex;
        flex-direction: column;
        gap: 10px;
        overflow: hidden;
    }

    .pane-head {
        display: flex;
        align-items: baseline;
        gap: 8px;
        padding: 0 6px;
    }

    .pane-count {
        font-size: 14px;
        font-weight: 500;
        color: var(--accent-color);
    }

    .pane-title {
        font-size: 15px;
        font-weight: 300;
        letter-spacing: -0.005em;
        color: var(--text-secondary);
    }

    h2 {
        font-size: 20px;
        font-weight: 300;
        letter-spacing: -0.015em;
    }

    .sub {
        font-size: 12px;
        color: var(--text-muted);
    }

    .create-form {
        display: flex;
        gap: 6px;
        padding: 0 4px;
    }

    .name-input {
        flex: 1;
        height: 32px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
        outline: none;
        min-width: 0;
        font-size: 12.5px;
    }

    .name-input:focus {
        border-color: var(--accent-color);
    }

    .create-btn {
        width: 32px;
        height: 32px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        display: grid;
        place-items: center;
        flex-shrink: 0;
    }

    .pl-list {
        flex: 1;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .section-divider {
        font-size: 10.5px;
        text-transform: uppercase;
        letter-spacing: 0.06em;
        color: var(--text-muted);
        padding: 10px 8px 4px;
    }

    .pl-item {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 7px 10px;
        border-radius: var(--radius-sm);
        color: var(--text-secondary);
        cursor: pointer;
    }

    .pl-item:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .pl-item.active {
        background: var(--accent-color-muted);
        color: var(--accent-color);
    }

    .pl-meta {
        flex: 1;
        min-width: 0;
    }

    .pl-name {
        font-size: 13px;
        font-weight: 500;
    }

    .pl-count {
        font-size: 11px;
        color: var(--text-muted);
    }

    .del-btn {
        width: 24px;
        height: 24px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0;
    }

    .pl-item:hover .del-btn {
        opacity: 1;
    }

    .del-btn:hover {
        color: var(--color-danger);
    }

    .detail-col {
        background: var(--bg-primary);
        padding: 16px 20px;
        display: flex;
        flex-direction: column;
        gap: 12px;
        overflow: hidden;
    }

    .detail-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding-bottom: 10px;
        border-bottom: 1px solid var(--border-subtle);
    }

    .detail-actions {
        display: flex;
        align-items: center;
        gap: 8px;
    }

    .secondary-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 5px 12px;
        border-radius: 999px;
        background: var(--bg-side-pane);
        border: 1px solid var(--border-subtle);
        font-size: 12px;
        font-weight: 500;
    }

    .secondary-btn:hover {
        border-color: var(--accent-color);
    }

    .play-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 5px 14px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12px;
        font-weight: 500;
    }

    .shuffle-icon {
        width: 28px;
        height: 28px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .shuffle-icon:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .picker-panel {
        border: 1px solid var(--border-subtle);
        background: var(--bg-side-pane);
        border-radius: var(--radius-md);
        padding: 10px;
        display: flex;
        flex-direction: column;
        gap: 8px;
        max-height: 230px;
    }

    .picker-search {
        height: 30px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
        outline: none;
        font-size: 12.5px;
    }

    .picker-list {
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 3px;
    }

    .picker-row {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 5px 6px;
        border-radius: var(--radius-sm);
    }

    .picker-row:hover {
        background: var(--bg-hover);
    }

    .picker-meta {
        flex: 1;
        min-width: 0;
        font-size: 12.5px;
    }

    .picker-sub {
        font-size: 11px;
        color: var(--text-muted);
    }

    .add-track-btn {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        padding: 4px 10px;
        border-radius: var(--radius-sm);
        background: var(--accent-color-muted);
        color: var(--accent-color);
        font-size: 12px;
        font-weight: 500;
    }

    .picker-empty {
        padding: 16px;
        text-align: center;
        color: var(--text-muted);
        font-size: 12px;
    }

    .track-list {
        flex: 1;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .track-row {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 6px 8px;
        border-radius: var(--radius-sm);
        cursor: pointer;
    }

    .track-row:hover {
        background: var(--bg-hover);
    }

    .track-row.current {
        background: var(--accent-color-subtle);
    }

    .track-row.current .t-title,
    .track-row.current .num {
        color: var(--accent-color);
        font-weight: 600;
    }

    .num {
        width: 24px;
        text-align: right;
        font-size: 11.5px;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
    }

    .t-meta {
        flex: 1;
        min-width: 0;
    }

    .t-title {
        font-size: 13px;
        font-weight: 500;
    }

    .t-artist {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .t-dur {
        font-size: 11.5px;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
    }

    .rm-btn {
        width: 24px;
        height: 24px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0;
    }

    .track-row:hover .rm-btn {
        opacity: 1;
    }

    .rm-btn:hover {
        background: var(--bg-active);
        color: var(--color-danger);
    }

    .empty {
        flex: 1;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        text-align: center;
        padding: 24px;
    }

    .mobile-back-bar,
    .mobile-more-btn,
    :global(.mobile-chevron) {
        display: none;
    }

    @media (max-width: 768px) {
        .playlists-split {
            display: flex;
            flex-direction: column;
            overflow-x: clip;
            max-width: 100%;
            min-width: 0;
        }

        .playlists-split:not(.mobile-detail) .detail-col {
            display: none;
        }

        .playlists-split.mobile-detail .sidebar-col {
            display: none;
        }

        .sidebar-col {
            flex: 1;
            background: var(--bg-primary);
            padding: 14px 16px 24px;
            min-width: 0;
            overflow-x: clip;
        }

        .name-input,
        .create-btn {
            height: 40px;
        }

        .create-btn {
            width: 44px;
        }

        .pl-item {
            min-height: 50px;
            padding: 8px 10px;
        }

        .del-btn {
            opacity: 1;
            width: 36px;
            height: 36px;
        }

        :global(.mobile-chevron) {
            display: block;
            color: var(--text-muted);
            flex-shrink: 0;
        }

        .detail-col {
            flex: 1;
            padding: 0 12px 16px;
        }

        .mobile-back-bar {
            display: flex;
            align-items: center;
            margin: 0 -12px;
            padding: 4px 6px;
            background: var(--bg-side-pane);
            border-bottom: 1px solid var(--border-subtle);
            flex-shrink: 0;
        }

        .mobile-back-btn {
            display: inline-flex;
            align-items: center;
            gap: 6px;
            min-height: 44px;
            padding: 0 8px;
            color: var(--accent-color);
            font-size: 14px;
            font-weight: 500;
        }

        .detail-header {
            flex-wrap: wrap;
            padding-top: 8px;
        }

        .secondary-btn,
        .play-btn {
            min-height: 36px;
        }

        .shuffle-icon {
            width: 38px;
            height: 38px;
        }

        .track-row {
            min-height: 52px;
            padding: 6px 2px 6px 6px;
        }

        .num {
            display: none;
        }

        .rm-btn {
            opacity: 1;
            width: 36px;
            height: 36px;
        }

        .mobile-more-btn {
            display: grid;
            place-items: center;
            width: 40px;
            height: 40px;
            border-radius: 50%;
            color: var(--text-muted);
            flex-shrink: 0;
        }
    }
</style>
