<script module lang="ts">
    // Reveal each artwork once per session: virtualized rows remount while
    // scrolling, and the load fade must not replay on every remount.
    const revealed = new Set<string>();
</script>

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
        alt = 'Portada',
        size,
        rounded = 'sm',
        shadow = 'none',
        className = '',
    }: Props = $props();

    // Track failed URL directly — zero $effect overhead per CoverArt instance
    let failedSrc = $state<string | null>(null);
    let loadedSrc = $state<string | null>(null);
    let src = $derived(resolveArtworkUrl(artworkId));

    let loaded = $derived(Boolean(src && (loadedSrc === src || revealed.has(src))));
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
            class:loaded
            onload={() => {
                loadedSrc = src;
                if (src) {
                    // Cap the session mark set: past a few thousand covers a replayed
                    // fade is cheaper than unbounded growth in a long mobile session.
                    if (revealed.size > 4000) revealed.clear();
                    revealed.add(src);
                }
            }}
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
        border-radius: 999px;
    }

    .shadow-sm {
        box-shadow: var(--picture-shadow);
    }

    .shadow-lg {
        box-shadow: var(--picture-shadow-lg);
    }

    /* Covers surface instead of popping in; the veil keeps the tone close to
       the old placeholder, so unloaded art never flashes bright. */
    img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        display: block;
        opacity: 0;
        transition: opacity 200ms var(--ease-out-quart);
    }

    img.loaded {
        opacity: 1;
    }

    .placeholder {
        width: 100%;
        height: 100%;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        background: var(--bg-cover);
    }
</style>
