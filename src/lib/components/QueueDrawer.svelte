<script lang="ts">
    import { Trash2, X } from 'lucide-svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import { appStore } from '../stores/app.svelte';
    import CoverArt from './CoverArt.svelte';
</script>

{#if appStore.queueDrawerOpen}
    <aside class="queue-drawer" aria-label="Playback Queue">
        <div class="drawer-header">
            <div>
                <h3>Play Queue</h3>
                <span class="sub tabular-num">
                    {appStore.playback.queue.length} track{appStore.playback.queue.length === 1 ? '' : 's'}
                </span>
            </div>
            <div class="header-actions">
                {#if appStore.playback.queue.length > 1}
                    <button
                        class="text-btn"
                        title="Clear upcoming queue"
                        onclick={() => appStore.clearQueue()}
                    >
                        <Trash2 size={13} />
                        <span>Clear</span>
                    </button>
                {/if}
                <button
                    class="icon-btn"
                    aria-label="Close queue"
                    onclick={() => {
                        appStore.queueDrawerOpen = false;
                    }}
                >
                    <X size={16} />
                </button>
            </div>
        </div>

        <div class="queue-list">
            {#if appStore.playback.queue.length === 0}
                <div class="empty">Queue is empty. Play any track or album to populate it.</div>
            {:else}
                {#each appStore.playback.queue as track, i (`${track.id}-${i}`)}
                    {@const isCurrent = appStore.playback.queueIndex === i}
                    <div class="queue-item" class:current={isCurrent}>
                        <button
                            class="item-main"
                            onclick={() => void appStore.playFromQueue(i)}
                        >
                            <CoverArt artworkId={track.artworkId} size={36} rounded="sm" />
                            <div class="meta">
                                <div class="title truncate">{track.title || track.fileName}</div>
                                <div class="artist truncate">{formatTrackArtist(track)}</div>
                            </div>
                            <span class="dur tabular-num">{formatDuration(track.durationMs)}</span>
                        </button>
                        <button
                            class="remove-btn"
                            aria-label="Remove from queue"
                            onclick={() => appStore.removeFromQueue(i)}
                        >
                            <X size={13} />
                        </button>
                    </div>
                {/each}
            {/if}
        </div>
    </aside>
{/if}

<style>
    .queue-drawer {
        width: 310px;
        flex-shrink: 0;
        background: color-mix(in srgb, var(--bg-side-pane) 92%, transparent);
        backdrop-filter: blur(18px);
        border-left: 1px solid var(--border-subtle);
        display: flex;
        flex-direction: column;
        height: 100%;
        overflow: hidden;
        z-index: 25;
    }

    .drawer-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 14px 14px 12px;
        border-bottom: 1px solid var(--border-subtle);
    }

    h3 {
        font-size: 14px;
        font-weight: 600;
    }

    .sub {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .header-actions {
        display: flex;
        align-items: center;
        gap: 6px;
    }

    .text-btn {
        display: flex;
        align-items: center;
        gap: 4px;
        font-size: 12px;
        color: var(--text-secondary);
        padding: 4px 8px;
        border-radius: var(--radius-sm);
    }

    .text-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .icon-btn {
        width: 28px;
        height: 28px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .icon-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .queue-list {
        flex: 1;
        overflow-y: auto;
        padding: 8px;
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .empty {
        padding: 32px 16px;
        text-align: center;
        color: var(--text-muted);
        font-size: 12.5px;
    }

    .queue-item {
        display: flex;
        align-items: center;
        gap: 4px;
        border-radius: var(--radius-sm);
        padding-right: 4px;
        content-visibility: auto;
        contain-intrinsic-size: auto 48px;
    }

    .queue-item:hover {
        background: var(--bg-hover);
    }

    .queue-item.current {
        background: var(--accent-color-subtle);
    }

    .item-main {
        flex: 1;
        min-width: 0;
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 6px 8px;
        text-align: left;
    }

    .meta {
        flex: 1;
        min-width: 0;
    }

    .title {
        font-size: 12.5px;
        font-weight: 500;
    }

    .queue-item.current .title {
        color: var(--accent-color);
        font-weight: 600;
    }

    .artist {
        font-size: 11.5px;
        color: var(--text-secondary);
    }

    .dur {
        font-size: 11px;
        color: var(--text-muted);
    }

    .remove-btn {
        width: 24px;
        height: 24px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0;
    }

    .queue-item:hover .remove-btn {
        opacity: 1;
    }

    .remove-btn:hover {
        background: var(--bg-active);
        color: var(--text-primary);
    }
</style>
