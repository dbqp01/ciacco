<script lang="ts">
    import { onMount } from 'svelte';
    import { MediaQuery } from 'svelte/reactivity';

    interface Props {
        positionMs: number;
        durationMs: number;
        isPlaying: boolean;
        /** Playback RMS (0..1): louder tracks draw a taller wave. */
        level?: number;
        onSeek: (positionMs: number) => void;
    }

    let { positionMs, durationMs, isPlaying, level = 0, onSeek }: Props = $props();

    let canvasEl = $state<HTMLCanvasElement | null>(null);
    let containerEl = $state<HTMLDivElement | null>(null);
    let isDragging = $state(false);
    let isHovering = $state(false);
    let dragRatio = $state(0);
    const reducedMotionQuery = new MediaQuery('(prefers-reduced-motion: reduce)');
    let reducedMotion = $derived(reducedMotionQuery.current);
    let pageVisible = $state(true);
    let inView = $state(true);
    let phase = 0;
    let ctx: CanvasRenderingContext2D | null = null;

    // The wave only animates when someone can actually see it
    let animating = $derived(isPlaying && !reducedMotion && pageVisible && inView);

    // Cached dimensions & theme colors — zero getBoundingClientRect / getComputedStyle inside 30fps RAF
    let cachedW = 0;
    let cachedH = 0;
    let cachedDpr = 1;
    let cachedAccent = '#4883e0';
    let cachedTrackColor = 'rgba(255,255,255,0.13)';

    let displayPositionMs = $derived(
        isDragging ? dragRatio * Math.max(durationMs, 1) : positionMs,
    );

    let progressRatio = $derived(
        durationMs > 0
            ? Math.max(0, Math.min(1, isDragging ? dragRatio : positionMs / durationMs))
            : 0,
    );

    function refreshCachedColors() {
        if (typeof window === 'undefined') return;
        // Read from the canvas' own ancestor so a local --accent-color override wins.
        const styles = getComputedStyle(containerEl ?? document.documentElement);
        cachedAccent = styles.getPropertyValue('--accent-color').trim() || '#4883e0';
        cachedTrackColor =
            styles.getPropertyValue('--border-strong').trim() || 'rgba(255,255,255,0.13)';
    }

    function syncCanvasSize() {
        const canvas = canvasEl;
        const container = containerEl;
        if (!canvas || !container) return;
        const rect = container.getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) return;
        cachedDpr = Math.min(window.devicePixelRatio || 1, 2);
        cachedW = Math.round(rect.width * cachedDpr);
        cachedH = Math.round(rect.height * cachedDpr);
        if (canvas.width !== cachedW || canvas.height !== cachedH) {
            canvas.width = cachedW;
            canvas.height = cachedH;
        }
    }

    function drawWave(currentRatio: number, animated: boolean) {
        const canvas = canvasEl;
        if (!canvas || cachedW <= 0 || cachedH <= 0) return;

        ctx ??= canvas.getContext('2d');
        if (!ctx) return;

        const w = cachedW;
        const h = cachedH;
        const dpr = cachedDpr;

        ctx.clearRect(0, 0, w, h);
        const midY = h / 2;
        const progressX = Math.max(0, Math.min(w, w * currentRatio));

        // Remaining track (subtle flat rail)
        ctx.beginPath();
        ctx.strokeStyle = cachedTrackColor;
        ctx.lineWidth = 2 * dpr;
        ctx.moveTo(progressX, midY);
        ctx.lineTo(w, midY);
        ctx.stroke();

        // Played track (wavy while playing & motion allowed, crisp flat line otherwise)
        ctx.beginPath();
        ctx.strokeStyle = cachedAccent;
        ctx.lineWidth = (isHovering || isDragging ? 3 : 2.5) * dpr;
        ctx.lineCap = 'round';

        const amp = animated && !reducedMotion ? (2.2 + Math.min(1, Math.max(0, level)) * 4) * dpr : 0;
        const wavelength = 24 * dpr;
        const step = 2 * dpr;

        if (amp > 0 && progressX > 4 * dpr) {
            for (let x = 0; x <= progressX; x += step) {
                const distFromEnd = Math.min(x, progressX - x);
                const edgeTaper = Math.min(1, distFromEnd / (14 * dpr));
                const y = midY + Math.sin((x / wavelength) * Math.PI * 2 - phase) * amp * edgeTaper;
                if (x === 0) ctx.moveTo(x, y);
                else ctx.lineTo(x, y);
            }
        } else if (progressX > 0) {
            ctx.moveTo(0, midY);
            ctx.lineTo(progressX, midY);
        }
        ctx.stroke();

        // Seek thumb
        if (durationMs > 0 && (isHovering || isDragging || currentRatio > 0)) {
            const thumbR = isDragging ? 5.5 : isHovering ? 4.5 : 3;
            const thumbX = Math.max(thumbR * dpr, Math.min(w - thumbR * dpr, progressX));
            ctx.beginPath();
            ctx.fillStyle = cachedAccent;
            ctx.arc(thumbX, midY, thumbR * dpr, 0, Math.PI * 2);
            ctx.fill();
        }
    }

    onMount(() => {
        refreshCachedColors();
        syncCanvasSize();
        drawWave(progressRatio, isPlaying && !reducedMotion);

        let ro: ResizeObserver | null = null;
        if (containerEl && typeof ResizeObserver !== 'undefined') {
            ro = new ResizeObserver(() => {
                syncCanvasSize();
                drawWave(progressRatio, isPlaying && !reducedMotion);
            });
            ro.observe(containerEl);
        }

        const onVisibility = () => {
            pageVisible = document.visibilityState === 'visible';
        };
        onVisibility();
        document.addEventListener('visibilitychange', onVisibility);

        // applyThemeToDom writes the vars, then fires this: the canvas repaints with the
        // accent that is actually on screen instead of racing the theme effect.
        const onThemeApplied = () => {
            refreshCachedColors();
            drawWave(progressRatio, isPlaying && !reducedMotion);
        };
        window.addEventListener('ciacco:theme-applied', onThemeApplied);

        let io: IntersectionObserver | null = null;
        if (containerEl && typeof IntersectionObserver !== 'undefined') {
            io = new IntersectionObserver(([entry]) => {
                inView = entry.isIntersecting;
            });
            io.observe(containerEl);
        }

        return () => {
            ro?.disconnect();
            io?.disconnect();
            document.removeEventListener('visibilitychange', onVisibility);
            window.removeEventListener('ciacco:theme-applied', onThemeApplied);
        };
    });

    // Static redraw when ratio/hover/drag changes while NOT in the RAF loop
    $effect(() => {
        const ratio = progressRatio;
        void isHovering;
        void isDragging;
        if (!animating && pageVisible && inView) {
            drawWave(ratio, false);
        }
    });

    // ~30fps RAF loop; depends only on `animating` (never torn down on 250ms ticks)
    $effect(() => {
        if (!animating) return;

        let rafId = 0;
        let lastFrame = performance.now();
        const frameInterval = 1000 / 30;

        const loop = (now: number) => {
            if (now - lastFrame >= frameInterval) {
                const dt = (now - lastFrame) / 1000;
                lastFrame = now;
                phase += dt * 5.0;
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

    // Touch: a seek only starts once the finger moves sideways, so scrolling past the bar never seeks.
    let touchStart: { x: number; y: number; id: number } | null = null;

    function onPointerDown(e: PointerEvent) {
        if (durationMs <= 0) return;
        if (e.pointerType === 'touch') {
            touchStart = { x: e.clientX, y: e.clientY, id: e.pointerId };
            return;
        }
        isDragging = true;
        dragRatio = computeRatioFromClientX(e.clientX);
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    }

    function onPointerMove(e: PointerEvent) {
        if (touchStart && !isDragging) {
            const dx = Math.abs(e.clientX - touchStart.x);
            const dy = Math.abs(e.clientY - touchStart.y);
            if (dy > 8 && dy > dx) {
                touchStart = null;
                return;
            }
            if (dx < 8) return;
            isDragging = true;
            (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        }
        if (!isDragging) return;
        dragRatio = computeRatioFromClientX(e.clientX);
        drawWave(dragRatio, isPlaying && !reducedMotion);
    }

    function onPointerUp(e: PointerEvent) {
        // A clean tap (no drag) on touch still seeks, like a mouse click.
        const tapped = touchStart !== null && !isDragging;
        touchStart = null;
        if (!isDragging && !tapped) return;
        dragRatio = computeRatioFromClientX(e.clientX);
        isDragging = false;
        onSeek(dragRatio * durationMs);
    }

    function onPointerCancel() {
        touchStart = null;
        isDragging = false;
    }
</script>

<div
    bind:this={containerEl}
    class="wavy-flush"
    role="slider"
    tabindex="0"
    aria-label="Posición de reproducción"
    aria-valuemin={0}
    aria-valuemax={Math.round(durationMs / 1000)}
    aria-valuenow={Math.round(displayPositionMs / 1000)}
    onpointerenter={() => {
        isHovering = true;
    }}
    onpointerleave={() => {
        isHovering = false;
    }}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={onPointerCancel}
    onkeydown={(e) => {
        if (durationMs <= 0) return;
        if (e.key === 'ArrowRight') onSeek(Math.min(durationMs, positionMs + 5000));
        if (e.key === 'ArrowLeft') onSeek(Math.max(0, positionMs - 5000));
    }}
>
    <canvas bind:this={canvasEl} class="wave-canvas"></canvas>
</div>

<style>
    .wavy-flush {
        width: 100%;
        height: 16px;
        cursor: pointer;
        display: flex;
        align-items: center;
        touch-action: pan-y;
        position: relative;
        z-index: 5;
        margin-top: -8px;
        margin-bottom: -8px;
    }

    .wave-canvas {
        width: 100%;
        height: 16px;
        display: block;
    }

    @media (max-width: 768px), (pointer: coarse) {
        .wavy-flush {
            height: 44px;
            margin-top: -14px;
            margin-bottom: -14px;
        }
    }
</style>
