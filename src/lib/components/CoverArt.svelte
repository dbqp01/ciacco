<script lang="ts">
    import { Disc3 } from 'lucide-svelte';
    import { resolveArtworkUrl } from '../api';

    interface Props {
        artworkId: string | null | undefined;
        alt?: string;
        size?: number;
        rounded?: 'sm' | 'md' | 'lg' | 'full';
        className?: string;
    }

    let { artworkId, alt = 'Cover art', size, rounded = 'md', className = '' }: Props = $props();

    let failed = $state(false);
    let src = $derived(resolveArtworkUrl(artworkId));

    $effect(() => {
        // Reset error state whenever source changes
        void src;
        failed = false;
    });
</script>

<div
    class="cover-art rounded-{rounded} {className}"
    style={size ? `width:${size}px;height:${size}px;` : undefined}
>
    {#if src && !failed}
        <img
            {src}
            {alt}
            loading="lazy"
            decoding="async"
            onerror={() => {
                failed = true;
            }}
        />
    {:else}
        <div class="placeholder">
            <Disc3 size={size ? Math.max(16, Math.round(size * 0.42)) : 36} strokeWidth={1.5} />
        </div>
    {/if}
</div>

<style>
    .cover-art {
        position: relative;
        overflow: hidden;
        background: var(--bg-elevated);
        flex-shrink: 0;
        aspect-ratio: 1 / 1;
        border: 1px solid var(--border-subtle);
    }

    .rounded-sm {
        border-radius: var(--radius-sm);
    }

    .rounded-md {
        border-radius: var(--radius-md);
    }

    .rounded-lg {
        border-radius: var(--radius-lg);
    }

    .rounded-full {
        border-radius: 9999px;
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
        background: radial-gradient(
            circle at 30% 25%,
            var(--accent-color-muted),
            var(--bg-elevated) 72%
        );
    }
</style>
