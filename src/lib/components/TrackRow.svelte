<script lang="ts">
    import { Heart, MoreVertical, X } from 'lucide-svelte';
    import { formatDuration, formatTrackArtist } from '../api';
    import CoverArt from './CoverArt.svelte';
    import PlayingBars from './PlayingBars.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Track } from '../types';

    interface Props {
        track: Track;
        index: number;
        list: Track[];
        isCurrent?: boolean;
        paused?: boolean;
        /** Absolutely position the row inside a virtualized list. */
        virtualized?: boolean;
        style?: string;
        /** Row number when not playing; defaults to index + 1. */
        number?: number;
        /** Undefined keeps formatTrackArtist; null hides the line. */
        artistLine?: string | null;
        cover?: 'none' | 'always' | 'mobile';
        coverSize?: number;
        albumColumn?: string | null;
        /** Replaces the heart with a "remove from list" button. */
        onRemove?: () => void;
    }

    let {
        track,
        index,
        list,
        isCurrent = false,
        paused = false,
        virtualized = false,
        style = '',
        number = index + 1,
        artistLine = undefined,
        cover = 'none',
        coverSize = 32,
        albumColumn = null,
        onRemove = undefined,
    }: Props = $props();

    let artistText = $derived(artistLine === undefined ? formatTrackArtist(track) : artistLine);
</script>

<div
    class="track-row"
    class:virtualized
    class:current={isCurrent}
    {style}
    role="button"
    tabindex="0"
    aria-current={isCurrent ? 'true' : undefined}
    onclick={() => void appStore.playTracks(list, index)}
    oncontextmenu={(e) => appStore.openTrackContextMenu(e, track, list)}
    onkeydown={(e) => {
        if (e.target !== e.currentTarget) return;
        if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            void appStore.playTracks(list, index);
        }
    }}
>
    <span class="t-num tabular-num">
        {#if isCurrent}
            <PlayingBars {paused} />
        {:else}
            {number}
        {/if}
    </span>
    {#if cover !== 'none'}
        <span class="t-cover" class:cover-mobile={cover === 'mobile'}>
            <CoverArt artworkId={track.artworkId} size={coverSize} rounded="sm" />
        </span>
    {/if}
    <div class="t-info">
        <div class="t-title truncate">{track.title || track.fileName}</div>
        {#if artistText}
            <div class="t-sub truncate">{artistText}</div>
        {/if}
    </div>
    {#if albumColumn}
        <span class="t-album truncate">{albumColumn}</span>
    {/if}
    {#if onRemove}
        <button
            class="rm-btn"
            title="Quitar de la lista"
            aria-label="Quitar de la lista"
            onclick={(e) => {
                e.stopPropagation();
                onRemove();
            }}
        >
            <X size={13} />
        </button>
    {:else}
        <button
            class="action-btn love-btn"
            class:loved={appStore.trackLove(track) === 1}
            aria-label={appStore.trackLove(track) === 1 ? 'Quitar de Me gusta' : 'Agregar a Me gusta'}
            onclick={(e) => {
                e.stopPropagation();
                void appStore.toggleTrackLove(track);
            }}
        >
            <Heart size={13} fill={appStore.trackLove(track) === 1 ? 'currentColor' : 'none'} />
        </button>
    {/if}
    <span class="t-dur tabular-num">{formatDuration(track.durationMs)}</span>
    <button
        class="mobile-more-btn"
        aria-label="Opciones de la canción"
        onclick={(e) => {
            e.stopPropagation();
            appStore.openTrackContextMenu(e, track, list);
        }}
    >
        <MoreVertical size={16} />
    </button>
</div>

<style>
    .track-row {
        display: flex;
        align-items: center;
        gap: 12px;
        width: 100%;
        padding: 8px;
        border-radius: var(--radius-md);
        cursor: pointer;
        transition:
            background-color var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--ease-out-quart);
    }

    .track-row.virtualized {
        position: absolute;
        top: 0;
        left: 0;
        padding: 0 8px;
        contain: layout style paint;
        will-change: transform;
    }

    .track-row:hover {
        background: var(--bg-hover);
    }

    .track-row:active {
        background: var(--bg-active);
    }

    .track-row.current {
        background: var(--accent-color-subtle);
    }

    .track-row.current .t-title,
    .track-row.current .t-num {
        color: var(--accent-text);
        font-weight: 600;
    }

    .t-num {
        width: 24px;
        text-align: right;
        font-size: var(--type-meta);
        color: var(--text-muted);
        flex-shrink: 0;
        transition: color var(--dur-fast) var(--ease-out-quart);
    }

    .t-cover {
        display: grid;
        flex-shrink: 0;
    }

    .t-cover.cover-mobile {
        display: none;
    }

    .t-info {
        flex: 1;
        min-width: 0;
    }

    .t-title {
        font-size: var(--type-body);
        font-weight: 500;
        color: var(--text-primary);
        transition: color var(--dur-fast) var(--ease-out-quart);
    }

    .t-sub {
        font-size: var(--type-meta);
        color: var(--text-secondary);
    }

    .t-album {
        flex: 0 1 30%;
        min-width: 0;
        font-size: var(--type-meta);
        color: var(--text-secondary);
    }

    .t-dur {
        font-size: var(--type-meta);
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .action-btn {
        width: 24px;
        height: 24px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0;
        pointer-events: none;
        flex-shrink: 0;
    }

    .track-row:hover .action-btn,
    .track-row:focus-within .action-btn,
    .action-btn.loved {
        opacity: 1;
        pointer-events: auto;
    }

    .love-btn.loved {
        color: var(--color-love);
    }

    .rm-btn {
        width: 24px;
        height: 24px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0;
        pointer-events: none;
        flex-shrink: 0;
    }

    .track-row:hover .rm-btn,
    .track-row:focus-within .rm-btn {
        opacity: 1;
        pointer-events: auto;
    }

    .rm-btn:hover {
        background: var(--bg-active);
        color: var(--color-danger);
    }

    .mobile-more-btn {
        display: none;
    }

    @media (max-width: 1100px) {
        .t-album {
            display: none;
        }
    }

    /* Touch devices have no hover, whatever their CSS width: show the touch actions. */
    @media (max-width: 768px), (hover: none) {
        .track-row {
            min-height: 52px;
            padding: 6px 4px 6px 8px;
        }

        .track-row.virtualized {
            padding: 0 4px 0 8px;
        }

        .t-cover.cover-mobile {
            display: grid;
        }

        .t-num,
        .action-btn {
            display: none;
        }

        .rm-btn {
            opacity: 1;
            pointer-events: auto;
            width: 44px;
            height: 44px;
        }

        .mobile-more-btn {
            display: grid;
            place-items: center;
            width: 44px;
            height: 44px;
            border-radius: 50%;
            color: var(--text-muted);
            flex-shrink: 0;
        }
    }
</style>
