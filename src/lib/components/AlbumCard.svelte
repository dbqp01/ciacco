<script lang="ts">
    import { Play } from 'lucide-svelte';
    import { formatAlbumArtist } from '../api';
    import { appStore } from '../stores/app.svelte';
    import type { Album } from '../types';
    import CoverArt from './CoverArt.svelte';

    interface Props {
        album: Album;
        /** Selection ring + aria-pressed; each view keeps its own selection model. */
        selected?: boolean;
        /** Secondary line; defaults to formatAlbumArtist(album). Pass '' to reserve an empty line. */
        subtitle?: string;
        coverRounded?: 'none' | 'sm' | 'md' | 'lg';
        coverShadow?: 'none' | 'sm' | 'lg';
        /** Single click / Enter: select or open the detail. The play button stops propagation. */
        onopen: (album: Album) => void;
    }

    let {
        album,
        selected = false,
        subtitle,
        coverRounded = 'sm',
        coverShadow = 'none',
        onopen,
    }: Props = $props();

    let title = $derived(album.title || 'Álbum desconocido');
    let subtitleText = $derived(subtitle ?? formatAlbumArtist(album));
</script>

<div
    class="album-card"
    class:selected
    role="button"
    tabindex="0"
    aria-pressed={selected}
    onclick={() => onopen(album)}
    ondblclick={() => appStore.playAlbum(album)}
    onkeydown={(e) => {
        if (e.target !== e.currentTarget) return;
        if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onopen(album);
        }
    }}
>
    <div class="cover">
        <CoverArt
            artworkId={album.artworkId}
            alt={album.title}
            rounded={coverRounded}
            shadow={coverShadow}
        />
        <button
            class="play"
            aria-label={`Reproducir ${title}`}
            onclick={(e) => {
                e.stopPropagation();
                appStore.playAlbum(album);
            }}
            ondblclick={(e) => e.stopPropagation()}
        >
            <Play size={15} fill="currentColor" />
        </button>
    </div>
    <div class="title truncate" title={title}>{title}</div>
    <div class="subtitle truncate">{subtitleText}</div>
</div>

<style>
    .album-card {
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 6px;
        border-radius: var(--radius-md);
        background: transparent;
        cursor: pointer;
        content-visibility: auto;
        contain-intrinsic-size: auto 196px;
        transition:
            transform var(--dur-med) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart);
    }

    .album-card:hover {
        background: var(--bg-hover);
        transform: translateY(-2px);
    }

    .album-card.selected {
        background: var(--accent-soft);
        box-shadow: inset 0 0 0 1px var(--accent-ring);
    }

    .cover {
        position: relative;
        width: 100%;
    }

    .play {
        position: absolute;
        right: 8px;
        bottom: 8px;
        width: 38px;
        height: 38px;
        border-radius: 50%;
        background: var(--accent-color);
        color: var(--color-on-accent);
        display: grid;
        place-items: center;
        box-shadow: var(--shadow-sm);
        opacity: 0;
        transition:
            opacity var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart);
    }

    /* Pointer devices reveal it; touch keeps it at rest below. */
    .album-card:hover .play,
    .album-card:focus-within .play {
        opacity: 1;
    }

    .play:hover {
        background: var(--accent-color-hover);
        transform: scale(1.06);
    }

    .play:active {
        transform: scale(0.94);
    }

    .title {
        font-size: var(--type-body);
        font-weight: 500;
        line-height: 1.3;
        color: var(--text-primary);
    }

    .subtitle {
        font-size: var(--type-meta);
        line-height: 1.3;
        min-height: 1.3em;
        color: var(--text-secondary);
    }

    /* Never hover-only: on touch keep the play affordance visible but compact so it doesn't crowd covers. */
    @media (hover: none) {
        .album-card {
            padding: 4px;
            gap: 5px;
        }

        .play {
            right: 6px;
            bottom: 6px;
            width: 34px;
            height: 34px;
            opacity: 1;
            background: color-mix(in srgb, var(--bg-primary) 76%, transparent);
            color: var(--text-primary);
            border: 1px solid color-mix(in srgb, var(--text-primary) 18%, transparent);
        }

        /* Visual stays compact on covers; the touch target still reaches 44px. */
        .play::before {
            content: '';
            position: absolute;
            inset: -5px;
            border-radius: 50%;
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .album-card,
        .play {
            transition: none;
        }

        .album-card:hover,
        .play:hover,
        .play:active {
            transform: none;
        }
    }
</style>
