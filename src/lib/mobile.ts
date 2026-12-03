/**
 * Runtime detection helpers for Android / touch-first mobile viewports.
 * Desktop (> 768px, non-Android) remains 100% unaffected.
 */
export const isAndroidUA: boolean =
    typeof navigator !== 'undefined' && /Android/i.test(navigator.userAgent);

export function isMobileViewport(): boolean {
    if (typeof window === 'undefined') return isAndroidUA;
    return window.matchMedia('(max-width: 768px)').matches;
}

export function isMobile(): boolean {
    return isAndroidUA || isMobileViewport();
}
