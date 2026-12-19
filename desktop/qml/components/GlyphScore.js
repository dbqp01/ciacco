.pragma library

// Timing shared by the vector package and the two-contour play morph.
// Stagger impulses across related strokes (queue, meters, three-dot menu).
function pulse(t, delay) {
    const x = Math.max(0, Math.min(1, (t - delay) / .68));
    return Math.sin(Math.PI * x);
}

// A short wind-up, a dash and a longer coast. Pause has a different rhythm:
// each stem crouches, leaves a small footmark and lands before the other.
function takeoff(t) {
    if (t < .18) return -2.25 * Math.sin(Math.PI * t / .36);
    if (t < .51) return 1.625 - 3.875 * Math.cos(Math.PI * (t - .18) / .33);
    return 2.75 * (1 + Math.cos(Math.PI * (t - .51) / .49));
}

function hop(t, delay) {
    const x = Math.max(0, Math.min(1, (t - delay) / .62));
    return x < .18 ? -.34 * Math.sin(Math.PI * x / .18)
                   : Math.sin(Math.PI * (x - .18) / .82);
}

function turn(icon, score) {
    const h = score.approach, p = score.press, r = score.release;
    const ease = 1 - Math.pow(1 - score.phase, 3);
    switch (icon) {
    case "repeat":
    case "repeat-one": return score.action === "press" ? 360 * ease : -18 * h + 10 * r;
    case "sync":
    case "refresh": return score.action === "press" ? 360 * ease : -36 * h + 50 * r;
    case "sun": return 24 * h + 90 * p - 15 * r;
    case "moon": return -12 * h - 24 * p + 7 * r;
    case "genres": return -17 * h + 24 * p + 10 * r;
    case "star": return -13 * h + 24 * p - 9 * r;
    case "palette": return -17 * h + 22 * p;
    case "plus": return -12 * h + 16 * p - 9 * r;
    case "close": return 7 * h - 9 * p + 5 * r;
    case "album": return score.action === "press" ? 360 * ease : -24 * h;
    default: return 0;
    }
}
