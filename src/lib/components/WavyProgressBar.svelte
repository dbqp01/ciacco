<script lang="ts">
    import { onMount } from 'svelte';
    import { formatDuration } from '../api';

    interface Props {
        positionMs: number;
        durationMs: number;
        isPlaying: boolean;
        onSeek: (positionMs: number) => void;
    }

    let { positionMs, durationMs, isPlaying, onSeek }: Props = $props();

    let canvasEl = $state<HTMLCanvasElement | null>(null);
    let containerEl = $state<HTMLDivElement | null>(null);
    let isDragging = $state(false);
    let dragRatio = $state(0);
    let reducedMotion = $state(false);
    let phase = 0;

    let displayPositionMs = $derived(
        isDragging ? dragRatio * Math.max(durationMs, 1) : positionMs,
    );

    let progressRatio = $derived(
        durationMs > 0
            ? Math.max(0, Math.min(1, isDragging ? dragRatio : positionMs / durationMs))
            : 0,
    );

    function getAccentColor(): string {
        if (typeof window === 'undefined') return '#1d7dd4';
        const val = getComputedStyle(document.documentElement)
            .getPropertyValue('--accent-color')
            .trim();
        return val || '#1d7dd4';
    }

    function getTrackColor(): string {
        if (typeof window === 'undefined') return 'rgba(255,255,255,0.16)';
        const val = getComputedStyle(document.documentElement)
            .getPropertyValue('--border-strong')
            .trim();
        return val || 'rgba(255,255,255,0.16)';
    }

    function drawWave(currentRatio: number, animated: boolean) {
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
        const midY = h / 2;
        const padX = 6 * dpr;
        const usableW = Math.max(1, w - padX * 2);
        const progressX = padX + usableW * currentRatio;

        // Remaining track (flat line)
        ctx.beginPath();
        ctx.strokeStyle = getTrackColor();
        ctx.lineWidth = 3 * dpr;
        ctx.lineCap = 'round';
        ctx.moveTo(progressX, midY);
        ctx.lineTo(padX + usableW, midY);
        ctx.stroke();

        // Played track (wavy when playing & motion allowed, flat otherwise)
        const accent = getAccentColor();
        ctx.beginPath();
        ctx.strokeStyle = accent;
        ctx.lineWidth = 3 * dpr;
        ctx.lineCap = 'round';

        const amp = animated && !reducedMotion ? 3.2 * dpr : 0;
        const wavelength = 22 * dpr;
        const step = 2 * dpr;

        if (amp > 0 && progressX > padX + 2) {
            for (let x = padX; x <= progressX; x += step) {
                const distFromEnd = Math.min(x - padX, progressX - x);
                const edgeTaper = Math.min(1, distFromEnd / (12 * dpr));
                const y = midY + Math.sin((x / wavelength) * Math.PI * 2 - phase) * amp * edgeTaper;
                if (x === padX) ctx.moveTo(x, y);
                else ctx.lineTo(x, y);
            }
        } else {
            ctx.moveTo(padX, midY);
            ctx.lineTo(progressX, midY);
        }
        ctx.stroke();

        // Seek thumb
        ctx.beginPath();
        ctx.fillStyle = accent;
        ctx.arc(progressX, midY, (isDragging ? 6 : 4.5) * dpr, 0, Math.PI * 2);
        ctx.fill();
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

    // ~30fps animation loop ONLY while playing and motion is allowed; single redraw otherwise
    $effect(() => {
        const playing = isPlaying;
        const ratio = progressRatio;
        const reduced = reducedMotion;

        drawWave(ratio, playing && !reduced);

        if (!playing || reduced) return;

        let rafId = 0;
        let lastFrame = performance.now();
        const frameInterval = 1000 / 30;

        const loop = (now: number) => {
            if (now - lastFrame >= frameInterval) {
                const dt = (now - lastFrame) / 1000;
                lastFrame = now;
                phase += dt * 5.2;
                drawWave(progressRatio, true);
            }
            rafId = requestAnimationFrame(loop);
        };

        rafId = requestAnimationFrame(loop);
        return () => cancelAnimationFrame(rafId);
    });

    function computeRatioFromClientX(clientX: number): number {
        const el = containerEl;
        if (!el) return 0;
        const rect = el.getBoundingClientRect();
        if (rect.width <= 0) return 0;
        return Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    }

    function onPointerDown(e: PointerEvent) {
        if (durationMs <= 0) return;
        isDragging = true;
        dragRatio = computeRatioFromClientX(e.clientX);
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    }

    function onPointerMove(e: PointerEvent) {
        if (!isDragging) return;
        dragRatio = computeRatioFromClientX(e.clientX);
        drawWave(dragRatio, isPlaying && !reducedMotion);
    }

    function onPointerUp(e: PointerEvent) {
        if (!isDragging) return;
        dragRatio = computeRatioFromClientX(e.clientX);
        isDragging = false;
        onSeek(dragRatio * durationMs);
    }
</script>

<div class="wavy-progress">
    <span class="time">{formatDuration(displayPositionMs)}</span>
    <div
        bind:this={containerEl}
        class="canvas-wrap"
        role="slider"
        tabindex="0"
        aria-label="Seek playback position"
        aria-valuemin={0}
        aria-valuemax={Math.round(durationMs / 1000)}
        aria-valuenow={Math.round(displayPositionMs / 1000)}
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
        onpointercancel={() => {
            isDragging = false;
        }}
        onkeydown={(e) => {
            if (durationMs <= 0) return;
            if (e.key === 'ArrowRight') onSeek(Math.min(durationMs, positionMs + 5000));
            if (e.key === 'ArrowLeft') onSeek(Math.max(0, positionMs - 5000));
        }}
    >
        <canvas bind:this={canvasEl} class="wave-canvas"></canvas>
    </div>
    <span class="time">{formatDuration(durationMs)}</span>
</div>

<style>
    .wavy-progress {
        display: flex;
        align-items: center;
        gap: 10px;
        width: 100%;
    }

    .time {
        font-size: 11px;
        font-variant-numeric: tabular-nums;
        color: var(--text-muted);
        min-width: 36px;
        text-align: center;
    }

    .canvas-wrap {
        flex: 1;
        height: 22px;
        cursor: pointer;
        display: flex;
        align-items: center;
        touch-action: none;
    }

    .wave-canvas {
        width: 100%;
        height: 22px;
        display: block;
    }
</style>
