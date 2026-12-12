/**
 * Native circular View Transition reveal for theme & accent changes.
 * Expands the newly styled UI in a crisp circle from the click origin so every
 * component transitions organically in place without an artificial flash overlay.
 */
export function runColorWaveTransition(
    event: MouseEvent | KeyboardEvent | null,
    applyChange: () => void,
): void {
    if (typeof window === 'undefined' || typeof document === 'undefined') {
        applyChange();
        return;
    }
    const lite = document.documentElement.dataset.lite === 'true';
    const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
    const startVT = (
        document as Document & {
            startViewTransition?: (cb: () => void) => {
                ready: Promise<void>;
                finished: Promise<void>;
            };
        }
    ).startViewTransition;

    if (lite || reduced || typeof startVT !== 'function') {
        applyChange();
        return;
    }

    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const hasPointer =
        event !== null && 'clientX' in event && (event.clientX !== 0 || event.clientY !== 0);
    const x = hasPointer ? event.clientX : vw / 2;
    const y = hasPointer ? event.clientY : vh / 2;
    const endRadius = Math.hypot(Math.max(x, vw - x), Math.max(y, vh - y));

    const root = document.documentElement;
    root.dataset.colorWave = 'true';

    let transition: { ready: Promise<void>; finished: Promise<void> };
    try {
        transition = startVT.call(document, () => {
            applyChange();
        });
    } catch {
        delete root.dataset.colorWave;
        applyChange();
        return;
    }

    transition.ready
        .then(() => {
            root.animate(
                {
                    clipPath: [
                        `circle(0px at ${x}px ${y}px)`,
                        `circle(${Math.ceil(endRadius)}px at ${x}px ${y}px)`,
                    ],
                },
                {
                    duration: 440,
                    easing: 'cubic-bezier(0.22, 1, 0.36, 1)',
                    pseudoElement: '::view-transition-new(root)',
                },
            );
        })
        .catch(() => {});

    transition.finished
        .finally(() => {
            delete root.dataset.colorWave;
        })
        .catch(() => {});
}
