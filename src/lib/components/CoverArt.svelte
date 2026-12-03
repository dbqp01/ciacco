<script lang="ts">
    import { Disc3 } from 'lucide-svelte';
    import { resolveArtworkUrl } from '../api';

    interface Props {
        artworkId: string | null | undefined;
        alt?: string;
        size?: number;
        rounded?: 'none' | 'sm' | 'md' | 'lg' | 'full';
        shadow?: 'none' | 'sm' | 'lg';
        className?: string;
    }

    let {
        artworkId,
        alt = 'Cover art',
        size,
        rounded = 'sm',
        shadow = 'none',
        className = '',
    }: Props = $props();

    // Track failed URL directly — zero $effect overhead per CoverArt instance
    let failedSrc = $state<string | null>(null);
    let src = $derived(resolveArtworkUrl(artworkId));
</script>

<div
    class="cover-art rounded-{rounded} shadow-{shadow} {className}"
    style={size ? `width:${size}px;height:${size}px;` : undefined}
>
    {#if src && failedSrc !== src}
        <img
            {src}
            {alt}
            width={size}
            height={size}
            loading="lazy"
            decoding="async"
            draggable="false"
            onerror={() => {
                failedSrc = src;
            }}
        />
    {:else}
        <div class="placeholder">
            <Disc3 size={size ? Math.max(16, Math.round(size * 0.42)) : 36} strokeWidth={1.35} />
        </div>
    {/if}
</div>

<style>
    .cover-art {
        position: relative;
        overflow: hidden;
        background: var(--bg-cover);
        flex-shrink: 0;
        aspect-ratio: 1 / 1;
        contain: strict;
    }

    .rounded-none {
        border-radius: 0;
    }

    .rounded-sm {
        border-radius: var(--cover-radius-sm, var(--radius-sm));
    }

    .rounded-md {
        border-radius: var(--cover-radius-md, var(--radius-md));
    }

    .rounded-lg {
        border-radius: var(--cover-radius-lg, var(--radius-lg));
    }

    .rounded-full {
        border-radius: 9999px;
    }

    .shadow-sm {
        box-shadow: var(--picture-shadow);
    }

    .shadow-lg {
        box-shadow: var(--picture-shadow-lg);
    }

    img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        display: block;
    }

    .placeholder {
        width: 100%;
        height: 100%;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        background: linear-gradient(
            135deg,
            var(--accent-soft) 0%,
            var(--bg-cover) 72%
        );
    }
</style>
