<script lang="ts">
    interface Props {
        paused?: boolean;
        size?: 'sm' | 'md';
        /** Scale the bars with the inherited --np-energy (Now Playing loudness). */
        energy?: boolean;
    }

    let { paused = false, size = 'sm', energy = false }: Props = $props();
</script>

<span class="playing-bars size-{size}" class:paused class:energy aria-hidden="true">
    <span class="bar b1"></span>
    <span class="bar b2"></span>
    <span class="bar b3"></span>
</span>

<style>
    .playing-bars {
        display: inline-flex;
        align-items: flex-end;
        justify-content: center;
        gap: 2px;
        height: 12px;
        width: 14px;
        flex-shrink: 0;
    }

    .playing-bars.size-md {
        height: 15px;
        width: 17px;
        gap: 2.5px;
    }

    .bar {
        width: 2.5px;
        height: 100%;
        border-radius: 1.5px;
        background: var(--accent-color);
        transform-origin: bottom center;
        will-change: transform;
        transition:
            transform 120ms var(--ease-out-quart),
            opacity 120ms var(--ease-out-quart);
    }

    .size-md .bar {
        width: 3px;
    }

    .b1 {
        animation: eq-bar-1 740ms ease-in-out infinite alternate;
    }

    .b2 {
        animation: eq-bar-2 580ms ease-in-out infinite alternate;
    }

    .b3 {
        animation: eq-bar-3 660ms ease-in-out infinite alternate;
    }

    /* Removing the animation lets the bars settle into the nub instead of
       freezing mid-keyframe; resume restarts them. */
    .paused .bar {
        animation: none;
        transform: scaleY(0.28);
        opacity: 0.65;
    }

    /* Now Playing: loudness scales the bars; --np-energy is inherited from the view. */
    .playing-bars.energy {
        transform-origin: bottom center;
        transform: scale(calc(0.92 + var(--np-energy, 0) * 0.26));
    }

    .playing-bars.energy:not(.paused) {
        opacity: calc(0.78 + var(--np-energy, 0) * 0.22);
    }

    @keyframes eq-bar-1 {
        0% {
            transform: scaleY(0.22);
        }
        50% {
            transform: scaleY(0.95);
        }
        100% {
            transform: scaleY(0.42);
        }
    }

    @keyframes eq-bar-2 {
        0% {
            transform: scaleY(0.75);
        }
        50% {
            transform: scaleY(0.28);
        }
        100% {
            transform: scaleY(1);
        }
    }

    @keyframes eq-bar-3 {
        0% {
            transform: scaleY(0.35);
        }
        50% {
            transform: scaleY(0.88);
        }
        100% {
            transform: scaleY(0.24);
        }
    }
</style>
