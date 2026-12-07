<script lang="ts">
    // Drawn play/pause: a filled, optically centred triangle with softly rounded corners
    // and two slim bars. Stroked icon fonts filled in turn into blobs at large sizes.
    interface Props {
        playing: boolean;
        size?: number;
    }

    let { playing, size = 20 }: Props = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" class="play-glyph">
    {#if playing}
        <rect x="6" y="4.5" width="4" height="15" rx="1.3" />
        <rect x="14" y="4.5" width="4" height="15" rx="1.3" />
    {:else}
        <!-- Centroid sits right of the box centre, so the triangle is nudged 1px right. -->
        <path d="M8.2 4.9c0-1.1 1.2-1.8 2.2-1.2l10 6.6c.9.6.9 1.8 0 2.4l-10 6.6c-1 .6-2.2-.1-2.2-1.2z" />
    {/if}
</svg>

<style>
    .play-glyph {
        display: block;
        fill: currentColor;
    }
</style>
