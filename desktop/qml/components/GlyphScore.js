.pragma library

// Every drawing lives in AppIcon's 24-unit coordinate system. Only the active
// score samples these contours; at rest AppIcon uses the unchanged master path.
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

function n(value) {
    return Math.round(100 * value) / 100;
}

function point(x, y) {
    return n(x) + " " + n(y);
}

function dot(x, y) {
    return "M" + point(x, y) + "h.01";
}

function box(x, y, size) {
    return "M" + point(x, y) + "h" + n(size) + "v" + n(size) + "h-" + n(size) + "z";
}

function circle(x, y, r) {
    return "M" + point(x, y - r) + "a" + point(r, r) + " 0 1 0 0 " + n(2*r)
           + "a" + point(r, r) + " 0 1 0 0 " + n(-2*r) + "z";
}

// Replace only the first MoveTo, keeping all the relative curves that follow.
function shift(path, x, y) {
    return path.replace(/^M[\d.]+ [\d.]+/, "M" + point(x, y));
}

function turn(icon, score) {
    const h = score.approach, p = score.press, r = score.release;
    const ease = 1 - Math.pow(1 - score.phase, 3);
    switch (icon) {
    case "repeat":
    case "repeat-one": return score.action === "press" ? 360 * ease : 0;
    case "sync":
    case "refresh": return score.action === "press" ? 360 * ease : -36 * h + 50 * r;
    case "sun": return 24 * h + 90 * p - 15 * r;
    case "moon": return -12 * h - 24 * p + 7 * r;
    case "genres": return -17 * h + 24 * p + 10 * r;
    case "star": return -13 * h + 24 * p - 9 * r;
    case "palette": return -17 * h + 22 * p;
    case "plus": return -27 * h + 90 * p - 45 * r;
    case "close": return 17 * h - 45 * p + 12 * r;
    case "album": return score.action === "press" ? 360 * ease : -24 * h;
    default: return 0;
    }
}

function draw(icon, base, score) {
    const t = score.phase, h = score.approach, p = score.press, r = score.release;
    const w = score.wave;
    const wind = h - 1.4 * p + .6 * r;
    const stroke = h + 1.45 * p - r;
    switch (icon) {
    case "timer": {
        // Opening winds up, an uncommitted dismissal unwinds. A chosen
        // duration engages the crown and gives the hand a final forward tick.
        const angle = -.25 * Math.PI + 2.9 * p - 2.45 * r + 1.45 * score.choice;
        return "M10 " + n(2 + 1.9 * score.choice - .8 * p) + "h4M12 14L"
                + point(12 + 4.24 * Math.cos(angle), 14 + 4.24 * Math.sin(angle))
                + circle(12, 14, 8);
    }
    case "clock":
    case "sleep": {
        const theta = 2.5 * (p - r) + 1.3 * h;
        return circle(12, 12, 8) + "M" + point(12 + 5*Math.sin(theta), 12 - 5*Math.cos(theta)) + "L12 12l3 2";
    }
    case "heart": {
        // Draw both lobes in a single uninterrupted contour. The fill and
        // sparks remain conditional on the actual library acknowledgment.
        const breath = h * (.7 - .85 * Math.cos(t * Math.PI * 4)) - p;
        return "M12 " + n(20 + breath) + "Q" + point(5-breath, 16.1) + " " + point(5-breath, 10.9)
             + "C" + point(5-breath, 6-1.2*breath) + " 10 5 12 8C14 5 " + point(19+breath, 6-1.2*breath)
             + " " + point(19+breath, 10.9) + "Q" + point(19+breath,16.1) + " 12 " + n(20+breath) + "Z";
    }
    case "queue": {
        // The bullet column stays registered. Three connected gestures:
        // riffle the pages, open like a fan, then cinch the whole stack.
        const hinge = 6 - 1.6*h - 2.1*p - 2.5*r;
        const spread = 6 + 5*h + 5.6*p - 2.6*r;
        let lines = "";
        for (let i = 0; i < 3; ++i) {
            const beat = score.action === "hover" ? pulse(t, .15*i) : 0;
            const y = 12 + (i - 1)*hinge;
            const end = 12 + (i - 1)*spread;
            const tip = 21 + (i === 1 ? 3 : .5)*h + 2.3*p - 4*r;
            lines += "M" + point(4 - p, y) + "h" + n(1.5 + 1.6*beat)
                   + "M" + point(10 + .9*beat - 1.5*p - r, y)
                   + "Q" + point(14 + p, y) + " " + point(tip, end);
        }
        return lines;
    }
    case "list": {
        let lines = "";
        for (let i = 0; i < 3; ++i) {
            const wave = score.action === "hover" ? pulse(t, .15*i) : 0;
            lines += "M" + point(4, 12 + (i-1) * (6 + p - 2.6*r)) + "H" + n(20 - 4*wave - 3*r);
        }
        return lines;
    }
    case "play": {
        const flight = score.action === "hover" ? takeoff(t) : 0;
        const speed = Math.max(0, flight) / 5.5;
        return shift(base, 7.5 + flight - 3*p + r, 4.8)
             + (speed > .01 ? "M" + point(4-5*speed,9) + "H" + n(4+flight) + "v1.7H" + n(4-5*speed)
                + "ZM" + point(4-2.6*speed,13) + "H" + n(4+flight) + "v1.7H" + n(4-2.6*speed) + "Z" : "");
    }
    case "pause": {
        const a = score.action === "hover" ? hop(t, 0) : 0;
        const b = score.action === "hover" ? hop(t, .38) : 0;
        return boxBar(6, 3 - 5*a + 6*p, 5, 18 - 1.5*a - 6*p)
             + boxBar(13, 3 - 5*b + 6*p, 5, 18 - 1.5*b - 6*p);
    }
    case "prev":
    case "next": {
        // The triangle winds back, catches the gate and kicks it outwards.
        const right = icon === "next", sign = right ? 1 : -1;
        const gate = base.indexOf("M", 1);
        const kick = 2.5 * h + 3.6 * p;
        const slip = sign * (3.7*p - 2.5*h);
        return shift(base.slice(0, gate), (right ? 5.4 : 18.6) + slip, 4.8)
             + boxBar((right ? 17 : 4) + sign*kick, 4 - h + 2*p, 3, 16 + 2*h - 4*p);
    }
    case "shuffle": {
        const top = 6 - n(2 * wind), bottom = 24 - top;
        return "M2 18H4C" + point(8+3*p,18) + " " + point(12-3*p,top) + " 16 " + top
                + "H22M18 " + n(top-4) + "l4 4-4 4M2 6H4Q7 6 " + point(7.5+h,8.2+p)
                + "M22 " + bottom + "H16Q14 " + bottom + " " + point(12.3+2*h,15.4)
                + "M18 " + n(bottom-4) + "l4 4-4 4";
    }
    case "repeat":
    case "repeat-one": {
        const top = n(17-4*h+2*r), left = n(24-top);
        return "M" + top + " 2l4 4-4 4M3 11v-1a4 4 0 0 1 4-4H" + n(top+4)
             + "M" + left + " 22l-4-4 4-4M21 13v1a4 4 0 0 1-4 4H" + n(left-4)
             + (icon === "repeat-one" ? "M11 10h1v4" : "");
    }
    case "volume":
    case "volume-low":
    case "volume-mute": {
        const cone = "M4 10v4h4l5 " + n(4+wind) + "V" + n(6-wind) + "L8 10z";
        if (icon === "volume-mute") {
            const a = 2.5 + wind;
            return cone + "M" + point(18.5-a,12-a) + "L" + point(18.5+a,12+a)
                 + "M" + point(18.5+a,12-a) + "L" + point(18.5-a,12+a);
        }
        const s = icon === "volume-low" ? 2.5 : 3;
        const first = 16 + wind, second = 18.5 + 2.4*h - p;
        return cone + "M" + point(first,12-s) + "Q" + point(first+3+wind,12) + " " + point(first,12+s)
             + (icon === "volume-low" ? "" : "M" + point(second,6.5-h) + "Q" + point(second+5,12)
                  + " " + point(second,17.5+h));
    }
    case "settings":
    case "sliders-horizontal":
    case "eq": {
        const mixer = icon === "eq", round = icon === "sliders-horizontal";
        const positions = mixer ? [12,10,14] : round ? [8,16,10] : [11,16,9];
        let bars = "";
        for (let j=0; j<3; ++j) {
            const sign = j === 1 ? -1 : 1;
            const pick = score.action === "hover" ? pulse(t,.15*j) : 0;
            const slide = sign * ((mixer?-1:1) * (5*pick - 3*r) + (mixer?3:-2)*p);
            const x = positions[j]+slide, y = 12 + (j-1) * (mixer ? 6 : round ? 7 : 5);
            bars += "M" + point(mixer || round ? 3 : 4,y) + "H" + n(x-2)
                  + "M" + point(x+2,y) + "H" + (mixer || round ? 21 : 20);
            if (round) bars += circle(x, y, 2);
            if (mixer) bars += "M" + point(x+2*sign, y-2) + "v4";
        }
        return bars;
    }
    case "moon":
    case "sun":
        return base;
    case "floating":
        return "M" + point(4-wind,5-3*wind) + "h" + n(16 + 2*wind)
                + "v10H" + n(4-wind) + "zM9 19h6M12 " + n(15-3*wind) + "V19";
    case "more": {
        let dots = "";
        for (let k=0; k<3; ++k) {
            const pop = score.action === "hover" ? 4*pulse(t,k*.15) : 0;
            dots += dot(12+(k-1)*(6-2.8*p+1.9*r), 12-pop+(k===1 ? 3*p-3*r : -2*p+3*r));
        }
        return dots;
    }
    case "lyrics":
        return "M5 5h14v10H9l-4 4zM8 9h" + n(8-4*wind) + "M8 12h" + n(5+3*wind);
    case "search": {
        const x = 11 - 2*h + 2*p + 1.8*r, y = 11 - h + 2*p - 2*r;
        return circle(x, y, 7 + h - p) + "M" + point(x+5.5, y+5.5) + "L21 21";
    }
    case "home":
        return "M4 " + n(11.2 - 2*stroke) + "L12 " + n(4-1.8*wind) + "L20 " + n(11.2 - 2*stroke)
               + "M6.5 " + n(9.6-2*stroke) + "V20h11V" + n(9.6-2*stroke);
    case "library":
        return "M4 " + n(5-p) + "h5V19H4zM11 " + n(5-3.5*h+2*p) + "h5V19h-5z"
             + "M" + point(18+2.6*wind,5) + "L20.8 18.7l-2 .4L" + point(16+2.6*wind,5.3) + "z";
    case "artists":
        return circle(9,7-2*wind,3) + "M3.5 20c.6-3.3 2.7-5 5.5-5s4.9 1.7 5.5 5"
             + "M" + point(17+h,5+2*wind) + "a2 2 0 1 0 0 4M16 12c2.5 0 4.2 1.4 4.7 4";
    case "arrow-left":
        return "M20 12H" + n(4-2.7*wind) + "m7-7-7 7 7 7";
    case "chevron-right":
    case "chevron-left": {
        const right = icon === "chevron-right", x = right ? 9 : 15;
        const sign = right ? 1 : -1;
        return "M" + point(x+sign*2*wind,5) + "L" + point(x+sign*(7+3.7*wind),12)
             + "L" + point(x+sign*2*wind,19);
    }
    case "chevron-down":
        return "M5 " + n(9+2*h-2*r) + "L12 " + n(16+4*h-9*p-6*r) + "L19 " + n(9+2*h-2*r);
    case "folder":
        const flap = h + 1.25*p + .65*r;
        return "M3 6h7l2 2h9v11H3zM3 19L" + point(3+2*flap,19-8*flap)
             + "H" + n(21+2*flap) + "L21 19";
    case "scan":
        return base.slice(0,base.lastIndexOf("M")) + "M7 " + n(12+5.5*w*Math.sin(2*Math.PI*t+2*p)) + "h10";
    case "expand": {
        const a = 3 - 1.9*wind, b = 24-a;
        return "M" + point(a+5,a) + "h-5v5M" + point(b-5,a) + "h5v5M" + point(a+5,b)
             + "h-5v-5M" + point(b-5,b) + "h5v-5";
    }
    case "minimize":
        return "M" + point(5+2*stroke,12+4*h+7*p) + "H" + n(19-2*stroke);
    case "maximize":
        return box(5-2*wind,5-2*wind,14+4*wind);
    case "restore":
        return box(8+1.8*wind,8+1.8*wind,11) + "M" + point(5-2*wind,16-2*wind) + "v-11h11";
    case "trash":
        return "M4 " + n(7-4*h+2*p) + "l16 " + n(3.5*h-1.9*p)
              + "M9 " + n(7-2.8*h+1.5*p) + "v-3h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5";
    case "edit":
        return "M" + point(4+4*h+7*p,20-2*h) + "h4L" + point(20+2*h,8-2*p)
             + "l-4-4L" + point(4+4*h+7*p,16-2*h) + "zM" + point(14+2*h,6-2*p) + "l4 4M4 20h" + n(10*h+14*p);
    case "check":
        return "M4 12l5 5L" + point(20-6*wind,6+6*wind);
    case "external":
        return "M" + point(14+2*wind,4-2*wind) + "h6v6M" + point(20+2*wind,4-2*wind) + "l-9 9M18 14v5H5V6h5";
    case "upload":
    case "download": {
        const up = icon === "upload", y = (up ? -1 : 1) * (2.5*h+4*p-2*r);
        return "M12 " + n((up?16:3)+y) + (up ? "v-13M6 " : "v12M7 ")
             + n((up?9:10)+y) + (up ? "l6-6 6 6" : "l5 5 5-5")
             + "M4 20Q12 " + n(20+6*p-4*r) + " 20 20";
    }
    case "album":
        // Turning a perfect circle alone reads as static. A short highlight
        // catches the record groove and follows the spin of the vinyl.
        return base + "M12 5.8a6.2 6.2 0 0 1 " + point(5.6*w, 3.5*w);
    case "music": {
        const a = 18-3*wind, b = 16+1.6*wind;
        return "M9 " + n(a) + "V5l10-2V" + n(b) + circle(6,a,3) + circle(16,b,3);
    }
    case "wifi":
        return "M2 " + n(8-2*stroke) + "a16 16 0 0 1 20 0M5 " + n(12-wind) + "a11 11 0 0 1 14 0"
             + "M8.5 15.5a5.7 5.7 0 0 1 7 0M12 19.5h.01";
    case "radio":
        return "M" + point(4.9-2*wind,19.1) + "c-4-4-4-10.2 0-14.2M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5"
             + "M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5M" + point(19.1+2*wind,4.9) + "c4 4 4 10.2 0 14.2M12 12h.01";
    case "info":
        return circle(12,12,9) + "M12 " + n(11+2*p) + "V16" + dot(12,8-2.9*h+2*p-1.5*r);
    case "warning":
        return "M12 4 21 20H3zM12 " + n(10-2*h) + "V" + n(14+2*p) + dot(12,17-2*h+1.7*p);
    case "sparkle": {
        const ray = 7 + 2.5*wind;
        return "M" + point(12,10-ray) + "L13.8 8.2L" + point(12+ray,10) + "L13.8 11.8L"
             + point(12,10+ray) + "L10.2 11.8L" + point(12-ray,10) + "L10.2 8.2Z";
    }
    case "grid": {
        const off = 1.7*wind;
        return box(4-off,4-off,7) + box(13+off,4-off,7) + box(4-off,13+off,7) + box(13+off,13+off,7);
    }
    case "mood":
    case "discord": {
        const face = icon === "mood" ? circle(12,12,9) : "M4 5h16v11H9l-5 4z";
        const y = icon === "mood" ? 15 : 13;
        return face + dot(8.5,10) + "M" + point(15.5-w,10) + "h" + n(.01+2*w)
             + "M8 " + y + "Q12 " + n(y+3+3*wind) + " 16 " + y;
    }
    default:
        return base;
    }
}

function boxBar(x, y, width, height) {
    const r = 1.25;
    return "M" + point(x+r,y) + "h" + n(width-2*r) + "q" + r + " 0 " + point(r,r)
         + "v" + n(height-2*r) + "q0 " + r + " " + point(-r,r) + "h" + n(2*r-width)
         + "q-" + r + " 0 " + point(-r,-r) + "v" + n(2*r-height) + "q0 -" + r + " " + point(r,-r) + "z";
}
