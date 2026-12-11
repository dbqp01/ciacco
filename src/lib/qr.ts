/** Accept only the plain SVG the Rust QR command emits; anything richer is dropped. */
export function sanitizeQrSvg(svg: string | null): string | null {
    if (!svg) return null;
    const trimmed = svg.trim();
    if (!trimmed.startsWith('<svg') || !trimmed.endsWith('</svg>')) return null;
    if (/<script|on\w+\s*=|javascript:|<foreignObject|<iframe|<object|<embed/i.test(trimmed)) {
        return null;
    }
    return trimmed;
}
