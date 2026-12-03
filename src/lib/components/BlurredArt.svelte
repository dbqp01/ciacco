<script lang="ts">
    // Cheap cover backdrop: the cover is drawn once into a 32px canvas and the GPU stretches it.
    // Bilinear upscaling of 32px is already soft, so no live CSS blur runs at screen size.
    interface Props {
        src: string | null | undefined;
        class?: string;
    }

    let { src, class: className = '' }: Props = $props();

    const SIZE = 32;
    let canvasEl = $state<HTMLCanvasElement | null>(null);
    let ready = $state(false);

    $effect(() => {
        const canvas = canvasEl;
        const url = src;
        ready = false;
        if (!canvas || !url) return;
        let cancelled = false;
        const img = new Image();
        img.decoding = 'async';
        img.onload = () => {
            if (cancelled) return;
            const ctx = canvas.getContext('2d');
            if (!ctx) return;
            ctx.clearRect(0, 0, SIZE, SIZE);
            ctx.filter = 'blur(1.5px)';
            // Overdraw past the edges so the blur does not fade to transparent at the borders.
            ctx.drawImage(img, -3, -3, SIZE + 6, SIZE + 6);
            ready = true;
        };
        img.src = url;
        return () => {
            cancelled = true;
            img.onload = null;
        };
    });
</script>

<canvas
    bind:this={canvasEl}
    class="blurred-art {className}"
    class:ready
    width={SIZE}
    height={SIZE}
    aria-hidden="true"
></canvas>

<style>
    .blurred-art {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        opacity: 0;
        transition: opacity 500ms var(--ease-out-soft);
        pointer-events: none;
    }

    .blurred-art.ready {
        opacity: var(--art-opacity, 1);
    }
</style>
