<script lang="ts">
    // Cheap cover backdrop: two 32px canvases ping-pong so the outgoing art stays painted
    // until the next frame is ready; the GPU stretches them and the browser crossfades.
    interface Props {
        src: string | null | undefined;
        class?: string;
    }

    let { src, class: className = '' }: Props = $props();

    const SIZE = 32;
    let canvasA = $state<HTMLCanvasElement | null>(null);
    let canvasB = $state<HTMLCanvasElement | null>(null);
    let front = $state(0); // which canvas is visible
    let painted = $state(false); // any canvas has pixels
    let drawIndex = 0; // plain: alternates only after a successful paint

    $effect(() => {
        const url = src;
        const layers = [canvasA, canvasB];
        if (!url) {
            painted = false;
            return;
        }
        let cancelled = false;
        const img = new Image();
        img.decoding = 'async';
        img.onload = () => {
            if (cancelled) return;
            const ctx = layers[drawIndex]?.getContext('2d');
            if (!ctx) return;
            ctx.clearRect(0, 0, SIZE, SIZE);
            ctx.filter = 'blur(1.5px)';
            // Overdraw past the edges so the blur does not fade to transparent at the borders.
            ctx.drawImage(img, -3, -3, SIZE + 6, SIZE + 6);
            front = drawIndex;
            painted = true;
            drawIndex = 1 - drawIndex;
        };
        img.src = url;
        return () => {
            cancelled = true;
            img.onload = null;
        };
    });
</script>

<div class="art-root {className}" aria-hidden="true">
    <canvas
        bind:this={canvasA}
        class="art-layer"
        class:on={painted && front === 0}
        width={SIZE}
        height={SIZE}
    ></canvas>
    <canvas
        bind:this={canvasB}
        class="art-layer"
        class:on={painted && front === 1}
        width={SIZE}
        height={SIZE}
    ></canvas>
</div>

<style>
    /* Wrapper keeps the consumer's opacity constant while the layers crossfade, so the
       composite never dips; isolation keeps .on's z-index below the consumer's scrims. */
    .art-root {
        position: absolute;
        inset: 0;
        pointer-events: none;
        isolation: isolate;
        opacity: var(--art-opacity, 1);
    }

    .art-layer {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        opacity: 0;
        transition: opacity 480ms var(--ease-out-soft);
        pointer-events: none;
    }

    .art-layer.on {
        opacity: 1;
        z-index: 1; /* incoming above outgoing */
    }

    /* Outgoing stays opaque under the incoming and drops after the fade, so the
       composite alpha is constant (no dip). shortcut: when src goes null both layers
       clear 480ms late; consumers unmount the component on null anyway. */
    .art-layer:not(.on) {
        transition: opacity 0s 480ms;
    }
</style>
