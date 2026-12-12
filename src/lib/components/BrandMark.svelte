<script lang="ts">
    import { onDestroy } from 'svelte';

    let {
        size = 24,
        class: className = '',
        live = false,
        level = 0,
    }: {
        size?: number;
        class?: string;
        live?: boolean;
        level?: number;
    } = $props();

    let energy = $derived(Number.isFinite(level) ? Math.max(0, Math.min(1, level)) : 0);

    // The record's spin is driven by JS so pausing can wind it down to upright
    // instead of teleporting the C back to its rest angle.
    // HTML wrapper, not the SVG <g>: Chromium cannot composite an SVG transform,
    // so spinning the group repaints the rail (and its backdrop blur) every vsync.
    let rotorEl = $state<HTMLDivElement | null>(null);
    let spin: Animation | null = null;
    let settle: Animation | null = null;
    let wasLive = false;
    // Keeps the record's clothes on while it winds down, so the disc dissolves
    // back into the C instead of popping off.
    let settling = $state(false);

    function restAngle(el: HTMLDivElement): number {
        const t = getComputedStyle(el).transform;
        if (!t || t === 'none') return 0;
        const m = new DOMMatrixReadOnly(t);
        const deg = (Math.atan2(m.b, m.a) * 180) / Math.PI;
        return deg < 0 ? deg + 360 : deg;
    }

    $effect(() => {
        const el = rotorEl;
        if (!el || live === wasLive) return;
        wasLive = live;
        if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;

        // Read the angle before cancelling: cancellation drops the transform.
        const from = restAngle(el);
        spin?.cancel();
        spin = null;
        settle?.cancel();
        if (live) {
            settling = false;
            spin = el.animate(
                [{ transform: 'rotate(0deg)' }, { transform: 'rotate(360deg)' }],
                { duration: 3000, iterations: Infinity, easing: 'linear' },
            );
            spin.currentTime = (from / 360) * 3000;
        } else if (from > 1) {
            // Finish the current turn at roughly the spin's own speed — the bezier
            // starts at that velocity — then brake, so the C lands upright.
            settling = true;
            const duration = Math.min(1500, Math.max(320, ((360 - from) / 0.12)));
            settle = el.animate(
                [{ transform: `rotate(${from}deg)` }, { transform: 'rotate(360deg)' }],
                { duration, easing: 'cubic-bezier(0.4, 0.4, 0.2, 1)' },
            );
            settle.onfinish = () => (settling = false);
        }
    });

    onDestroy(() => {
        spin?.cancel();
        settle?.cancel();
    });
</script>

<!-- The C draws itself on mount and breathes while idle. While music plays it
     becomes a record: body and label appear, a gloss rides the rim,
     and the whole mark spins; the center dot swells with the RMS. -->
<div class="brand-rotor" bind:this={rotorEl} style:--mark-energy={energy}>
    <svg
        class="brand-mark {className}"
        class:live
        class:settling
        viewBox="0 0 24 24"
        width={size}
        height={size}
        fill="none"
        aria-hidden="true"
    >
        <circle class="vinyl" cx="12" cy="12" r="8.2" fill="currentColor" />
        <circle class="label" cx="12" cy="12" r="3.3" fill="currentColor" />
        <g class="rotor">
            <g class="orbit orbit-outer">
            <path
                class="gloss"
                d="M4.3 9.2A8.2 8.2 0 0 1 9.2 4.3"
                stroke="currentColor"
                stroke-width="1.1"
                stroke-linecap="round"
            />
            <path
                d="M17.8 6.2A8.2 8.2 0 1 0 17.8 17.8"
                pathLength="100"
                class="arc outer"
                stroke="currentColor"
                stroke-width="2.6"
                stroke-linecap="round"
            />
        </g>
        <g class="orbit orbit-inner">
            <path
                d="M15.25 8.75A4.6 4.6 0 1 0 15.25 15.25"
                pathLength="100"
                class="arc inner"
                stroke="currentColor"
                stroke-width="2.2"
                stroke-linecap="round"
            />
        </g>
    </g>
    </svg>
    <span class="dot-pop" aria-hidden="true"><span class="dot"></span></span>
</div>

<style>
    /* HTML layer so the live spin is composited instead of repainting the rail. */
    .brand-rotor {
        position: relative;
        display: block;
        transform-origin: center;
        will-change: transform;
    }

    .brand-mark {
        display: block;
        overflow: visible;
    }

    .rotor,
    .orbit {
        transform-box: view-box;
        transform-origin: center;
    }

    /* After the draw-in the arcs breathe open and shut instead of spinning
       forever, so the mark always stays readable as a C. Paused while idle:
       an SVG transform animation repaints the frame every vsync, which keeps
       the whole window (and its backdrop blurs) rendering while nothing plays. */
    .orbit-outer {
        animation: brand-sway 7.5s ease-in-out 1.1s infinite alternate;
        animation-play-state: paused;
    }

    .orbit-inner {
        animation: brand-sway 7.5s ease-in-out 1.1s infinite alternate-reverse;
        animation-play-state: paused;
    }

    .brand-mark.live .orbit-outer,
    .brand-mark.live .orbit-inner {
        animation-play-state: running;
    }

    /* pathLength=100 turns the dash draw into a unit-length stroke. */
    .arc {
        stroke-dasharray: 100;
        stroke-dashoffset: 100;
        animation: brand-draw 950ms var(--ease-out-quart) 120ms forwards;
    }

    /* While a cover with two distinct hues plays, applyThemeToDom sets these so
       the big C, small c and centre dot each borrow one; otherwise currentColor. */
    .arc.outer {
        stroke: var(--brand-c-outer, currentColor);
    }

    .arc.inner {
        animation-duration: 750ms;
        animation-delay: 320ms;
        stroke: var(--brand-c-inner, currentColor);
    }

    .vinyl,
    .label,
    .gloss {
        opacity: 0;
        transition: opacity 320ms var(--ease-out-quart);
    }

    .brand-mark.live .vinyl,
    .brand-mark.settling .vinyl,
    .brand-mark.live .label,
    .brand-mark.settling .label {
        opacity: 0;
    }

    .brand-mark.live .gloss,
    .brand-mark.settling .gloss {
        opacity: 0.5;
    }

    /* The JS rotor owns the turn while playing and while it winds down; the
       idle sway hands over once the disc settles. */
    .brand-mark.live .orbit-outer,
    .brand-mark.live .orbit-inner,
    .brand-mark.settling .orbit-outer,
    .brand-mark.settling .orbit-inner {
        animation: none;
    }

    .dot-pop {
        position: absolute;
        inset: 0;
        display: grid;
        place-items: center;
        pointer-events: none;
        animation: brand-pop 460ms var(--ease-spring) 700ms backwards;
    }

    /* HTML dot layer: GPU-composited transform so 18 Hz RMS pulse never repaints the SVG or rail blur. */
    .dot {
        width: 15%;
        height: 15%;
        border-radius: 50%;
        background: var(--brand-dot, var(--accent-color));
        transform: scale(calc(1 + var(--mark-energy, 0) * 0.7));
        transition: transform 140ms linear;
        will-change: transform;
    }

    @keyframes brand-sway {
        from {
            transform: rotate(-7deg);
        }
        to {
            transform: rotate(7deg);
        }
    }

    @keyframes brand-draw {
        to {
            stroke-dashoffset: 0;
        }
    }

    @keyframes brand-pop {
        from {
            transform: scale(0);
            opacity: 0;
        }
        to {
            transform: scale(1);
            opacity: 1;
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .orbit,
        .dot-pop,
        .dot {
            animation: none;
        }
        .arc {
            animation: none;
            stroke-dasharray: none;
            stroke-dashoffset: 0;
        }
        .dot {
            transform: none;
        }
    }
</style>
