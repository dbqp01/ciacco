<script lang="ts">
    import { onMount } from 'svelte';
    import { getVisualizerDataCmd } from '../api';

    interface Props {
        active: boolean;
        isPlaying: boolean;
    }

    let { active, isPlaying }: Props = $props();

    const BIN_COUNT = 48;
    let canvasEl = $state<HTMLCanvasElement | null>(null);
    let reducedMotion = $state(false);
    let smoothed = new Float32Array(BIN_COUNT);

    function getThemeColors(): { accent: string; accentSoft: string } {
        if (typeof window === 'undefined') {
            return { accent: '#4883e0', accentSoft: 'rgba(72, 131, 224, 0.14)' };
        }
        const styles = getComputedStyle(document.documentElement);
        return {
            accent: styles.getPropertyValue('--accent-color').trim() || '#4883e0',
            accentSoft:
                styles.getPropertyValue('--accent-color-muted').trim() ||
                'rgba(72, 131, 224, 0.19)',
        };
    }

    function drawSpectrum(bins: Float32Array) {
        const canvas = canvasEl;
        if (!canvas) return;
        const rect = canvas.getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) return;

        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        const w = Math.round(rect.width * dpr);
        const h = Math.round(rect.height * dpr);
        if (canvas.width !== w || canvas.height !== h) {
            canvas.width = w;
            canvas.height = h;
        }

        const ctx = canvas.getContext('2d');
        if (!ctx) return;
        ctx.clearRect(0, 0, w, h);

        const { accent, accentSoft } = getThemeColors();
        const padX = 20 * dpr;
        const padBottom = 18 * dpr;
        const usableW = Math.max(1, w - padX * 2);
        const maxBarH = Math.max(12, h - padBottom - 20 * dpr);
        const gap = 4 * dpr;
        const barW = Math.max(2 * dpr, (usableW - gap * (BIN_COUNT - 1)) / BIN_COUNT);

        // Bars
        const grad = ctx.createLinearGradient(0, h - padBottom - maxBarH, 0, h - padBottom);
        grad.addColorStop(0, accent);
        grad.addColorStop(1, accentSoft);

        ctx.fillStyle = grad;
        for (let i = 0; i < BIN_COUNT; i++) {
            const v = Math.max(0.02, Math.min(1, bins[i]));
            const bh = v * maxBarH;
            const x = padX + i * (barW + gap);
            const y = h - padBottom - bh;
            const radius = Math.min(barW / 2, 4 * dpr);

            ctx.beginPath();
            ctx.roundRect(x, y, barW, bh, [radius, radius, 0, 0]);
            ctx.fill();
        }

        // Smooth wave crest overlay
        ctx.beginPath();
        ctx.strokeStyle = accent;
        ctx.lineWidth = 2 * dpr;
        ctx.globalAlpha = 0.7;
        for (let i = 0; i < BIN_COUNT; i++) {
            const v = Math.max(0.02, Math.min(1, bins[i]));
            const x = padX + i * (barW + gap) + barW / 2;
            const y = h - padBottom - v * maxBarH - 6 * dpr;
            if (i === 0) ctx.moveTo(x, y);
            else ctx.lineTo(x, y);
        }
        ctx.stroke();
        ctx.globalAlpha = 1;
    }

    onMount(() => {
        if (window.matchMedia) {
            const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
            reducedMotion = mq.matches;
            const onChange = (e: MediaQueryListEvent) => {
                reducedMotion = e.matches;
            };
            mq.addEventListener('change', onChange);
            return () => mq.removeEventListener('change', onChange);
        }
    });

    // Poll get_visualizer_data at ~30fps ONLY while visible and playing
    $effect(() => {
        if (!active || !isPlaying || reducedMotion) {
            smoothed.fill(0.03);
            drawSpectrum(smoothed);
            return;
        }

        let cancelled = false;
        let inFlight = false;
        let rafId = 0;
        let lastPoll = 0;
        const intervalMs = 1000 / 30;

        const tick = (now: number) => {
            if (cancelled) return;
            if (now - lastPoll >= intervalMs && !inFlight) {
                lastPoll = now;
                inFlight = true;
                void getVisualizerDataCmd(BIN_COUNT)
                    .then((data) => {
                        if (cancelled) return;
                        const incoming = data.bins ?? [];
                        for (let i = 0; i < BIN_COUNT; i++) {
                            const target = Math.max(0, Math.min(1, incoming[i] ?? 0));
                            smoothed[i] =
                                target > smoothed[i]
                                    ? smoothed[i] * 0.45 + target * 0.55
                                    : smoothed[i] * 0.8 + target * 0.2;
                        }
                        drawSpectrum(smoothed);
                    })
                    .catch(() => {
                        // ignore transient errors
                    })
                    .finally(() => {
                        inFlight = false;
                    });
            }
            rafId = requestAnimationFrame(tick);
        };

        rafId = requestAnimationFrame(tick);
        return () => {
            cancelled = true;
            cancelAnimationFrame(rafId);
        };
    });
</script>

<div class="visualizer-wrap">
    <canvas bind:this={canvasEl} class="visualizer-canvas"></canvas>
    {#if !isPlaying}
        <div class="hint">Play a track to see the real-time FFT spectrum</div>
    {:else if reducedMotion}
        <div class="hint">Visualizer animation paused (prefers-reduced-motion)</div>
    {/if}
</div>

<style>
    .visualizer-wrap {
        width: 100%;
        height: 100%;
        position: relative;
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 20px;
    }

    .visualizer-canvas {
        width: 100%;
        height: 100%;
        max-height: 360px;
        display: block;
    }

    .hint {
        position: absolute;
        bottom: 24px;
        font-size: 12.5px;
        color: var(--text-muted);
        background: var(--bg-secondary);
        padding: 6px 12px;
        border-radius: 999px;
        border: 1px solid var(--border-subtle);
    }
</style>
