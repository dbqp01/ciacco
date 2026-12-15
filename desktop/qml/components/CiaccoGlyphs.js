.pragma library
.import "GlyphScore.js" as Score

// Ciacco's native 24-unit drawing set (internal name: Tratto).
// A glyph's still and every action pose share the very same control points.
// Qt caches this library per engine; it does no frame work while at rest.
var version = "1.0.0";
var families = Object.freeze({
    home: "collection", library: "collection", artists: "collection", album: "collection",
    music: "collection", lyrics: "collection", genres: "collection", list: "collection",
    grid: "collection", folder: "collection", search: "collection",
    queue: "deck", heart: "deck", play: "deck", pause: "deck",
    next: "deck", prev: "deck", shuffle: "deck", repeat: "deck",
    "repeat-one": "deck", volume: "deck", "volume-low": "deck", "volume-mute": "deck",
    eq: "deck", timer: "deck", clock: "deck", sleep: "deck",
    settings: "tools", "sliders-horizontal": "tools", palette: "tools", scan: "tools",
    refresh: "tools", sync: "tools", moon: "tools", sun: "tools",
    wifi: "tools", radio: "tools", sparkle: "tools",
    "arrow-left": "route", "chevron-left": "route", "chevron-right": "route", "chevron-down": "route",
    expand: "route", floating: "route", more: "route", plus: "route",
    minimize: "system", maximize: "system", restore: "system", close: "system",
    edit: "actions", check: "actions", external: "actions", trash: "actions",
    upload: "actions", download: "actions", star: "actions",
    info: "signals", warning: "signals", discord: "signals", mood: "signals"
});
var neutral = Object.freeze({action: "", phase: 0, wave: 0, approach: 0, press: 0, release: 0, choice: 0});
var stills = Object.create(null);
var fallback = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z";

function has(icon) {
    return typeof families[icon] === "string";
}

function rest(icon) {
    if (!has(icon)) return fallback;
    if (!stills[icon]) stills[icon] = draw(icon, neutral);
    return stills[icon];
}

function n(value) { return Math.round(100 * value) / 100; }
function pt(x, y) { return n(x) + " " + n(y); }
function circle(x, y, r) {
    return "M" + pt(x, y-r) + "a" + pt(r,r) + " 0 1 0 0 " + n(2*r)
         + "a" + pt(r,r) + " 0 1 0 0 " + n(-2*r) + "z";
}

function tile(x,y,w,h,r) {
    // Continuous corners stay round when a fingertip presses them inwards.
    return "M" + pt(x+r,y) + "h" + n(w-2*r) + "q" + pt(r,0) + " " + pt(r,r)
         + "v" + n(h-2*r) + "q" + pt(0,r) + " " + pt(-r,r) + "h" + n(2*r-w)
         + "q" + pt(-r,0) + " " + pt(-r,-r) + "v" + n(2*r-h)
         + "q" + pt(0,-r) + " " + pt(r,-r) + "z";
}

function dot(x,y) { return "M" + pt(x-.115,y) + "h.23"; }

function ripple(x, length, bow) {
    return "M" + pt(x,12-length) + "q" + pt(bow,length) + " " + pt(0,2*length);
}

function corners(edge, size) {
    const far = 24-edge;
    return "M" + pt(edge+size,edge) + "H" + n(edge) + "v" + n(size)
         + "M" + pt(far-size,edge) + "H" + n(far) + "v" + n(size)
         + "M" + pt(edge+size,far) + "H" + n(edge) + "v" + n(-size)
         + "M" + pt(far-size,far) + "H" + n(far) + "v" + n(-size);
}

// The porch opens, record jackets lift from a shelf, two singers answer,
// and a needle catches the light on a rotating groove.
function collection(icon, g) {
    const h = g.approach, p = g.press, r = g.release, t = g.phase;
    const swing = h - p + .65*r;
    switch (icon) {
    case "home": {
        const roof = 3.15 - 1.65*h + 1.55*p;
        const door = 14 - 3.5*h + 2*p;
        return "M2.5 " + n(11-1.4*h) + "L" + pt(10.55,roof+.65) + "Q" + pt(12,roof-.65)
             + " " + pt(13.45,roof+.65) + "L21.5 " + n(11-1.4*h)
             + "M5 9.5V18Q5 20.6 7.7 20.6H9.5V" + n(door+1.8) + "q0 -2.4 2.5 -2.4t2.5 2.4V20.6H16.3Q19 20.6 19 18V9.5";
    }
    case "library": {
        const lift = 3.3*h - 1.4*p;
        const lean = 1.5*swing;
        return "M3.2 5.7Q3.2 4 5 4H6Q7.8 4 7.8 5.7V20H3.2ZM3.2 15.7H7.8"
             + "M11.5 " + n(6.7-lift) + "V" + n(20-lift)
             + "M" + pt(15.1-lean,5.3+p) + "l3.2 -.85L" + pt(21.7+.7*lean,19.1) + "l-3.2 .85Z";
    }
    case "artists": {
        const lead = -2*h+1.75*p, echo = 1.75*h-1.9*p;
        return circle(9,7.45+lead,3.55)
             + "M2.8 20.4C2.8 " + n(12+.9*lead) + " 15.2 " + n(12+.9*lead) + " 15.2 20.4"
             + "M16 " + n(5.25+echo) + "c4.7 0 4.7 5.9 0 5.9"
             + "M17 " + n(14.6+.7*echo) + "Q21.3 " + n(15+.9*echo) + " 21.3 19.5";
    }
    case "album": {
        const spread = .8*h - .65*p;
        return circle(12,12,9.45) + circle(12,12,2.15 + spread)
             + "M6 11Q6.9 6.75 " + pt(11+3*h,6.1)
             + "M18 13Q17 17.5 " + pt(13-3*p,17.9);
    }
    case "music": {
        const a = 17.55 - 3.3*swing, b = 15.25 + 1.9*swing;
        return "M9 " + n(a) + "V" + n(7.8-1.8*h) + "q0 -1.6 1.68 -2L18 " + n(4.15+1.3*swing)
             + "q2 -.5 2 1.65V" + n(b)
             + "M9 " + n(a) + "c0 3.6 -6.3 4.35 -6.3 .6s6.3 -4.2 6.3 -.6z"
             + "M20 " + n(b) + "c0 3.6 -6.3 4.35 -6.3 .6s6.3 -4.2 6.3 -.6z";
    }
    case "lyrics": {
        const tail = 20.65+.95*h-3.6*p-4.1*r;
        return "M7 3.5H17Q21.2 3.5 21.2 7.65V12.5Q21.2 16.8 17 16.8H"
             + n(10.3+2*swing) + "L" + pt(5.7+h,tail)
             + "V16.5Q2.8 15.8 2.8 12.4V7.65Q2.8 3.5 7 3.5Z"
             + "M7.15 8H" + n(16.6-4.3*h+1.1*p-5.7*r) + "M7.15 12.25H" + n(13+4*h-2*p-2.7*r);
    }
    case "genres": {
        // The little eyelet holds the corner as a paper tag pivots.
        const swingX = 1.8*h - 1.3*p;
        return "M4.6 3.45H" + n(10.5+swingX)
             + "Q" + pt(11.7+swingX,3.45) + " " + pt(12.45+swingX,4.2)
             + "L20.5 12.5Q21.55 13.55 20.45 14.65L14.5 20.55Q13.5 21.6 12.4 20.5"
             + "L4.1 " + n(12.3+swingX) + "Q3.35 " + n(11.5+swingX)
             + " 3.35 " + n(10.55+swingX) + "V4.9Q3.35 3.45 4.6 3.45ZM7.8 7.9h.45";
    }
    case "folder": {
        // A folder with a separate lip. The back never leaves the shelf.
        const x = 4.5+2.4*h-1.3*p+.7*r, y = 10-2.3*h+3*p-1.3*r;
        return "M3.05 17.8V6.8Q3.05 4.6 5.15 4.6H9L11.6 7H18.6Q20.4 7 20.4 8.7V"
             + n(Math.max(8.7,y)) + "M3.05 17.8L" + pt(x-.7,y+1) + "q.15 -1 1.3 -1H20.75"
             + "q1.15 0 .95 1.1L20.5 17.8Q20.2 19.7 18.45 19.7H5Q3 19.7 3.05 17.8Z";
    }
    case "list": {
        let lines = "";
        for (let i = 0; i < 3; ++i) {
            const pulse = g.action === "hover" ? Score.pulse(t,.15*i) : 0;
            const y = 12+(i-1)*(6+p-2.2*r);
            lines += "M" + pt(3.5+2*p,y) + "H" + n((i===2 ? 14.5 : 20.5)+(i===2 ? 5 : -5)*pulse-3*r);
        }
        return lines;
    }
    case "grid": {
        let squares = "";
        for (let i = 0; i < 4; ++i) {
            const ease = g.action === "hover" ? Score.pulse(t,.09*i) : 0;
            const offset = 1.45*ease-.6*p+.7*r;
            squares += tile(i%2 ? 13.75+offset : 3.35-offset, i>1 ? 13.75+offset : 3.35-offset, 6.9, 6.9, 1.72+1.65*p);
        }
        return squares;
    }
    case "search": {
        const x = 10.25 - 1.7*h + 1.85*p + 1.6*r, y = 10.25 - .7*h + 1.9*p - 1.8*r;
        const radius = 6.9 + 1.1*h - 1.15*p;
        const d = radius*Math.SQRT1_2;
        return circle(x,y,radius) + "M" + pt(x+d,y+d) + "L20.75 20.75"
             + (h > .08 ? "M" + pt(x-4,y-.7) + "q.5 -2.6 " + pt(3.2*h,-3*h) : "");
    }
    }
    return fallback;
}

function deck(icon, g) {
    const h = g.approach, p = g.press, r = g.release, t = g.phase;
    switch (icon) {
    case "queue": {
        // Three leaves, a shorter bottom edge, one spine. Keep all three
        // roots ordered even when the tips spread or the stack folds up.
        const hinge = 5.95 - 1.45*h - 2*p - 2.4*r;
        const spread = 6.4 + 4.6*h + 5*p - 2.9*r;
        let leaves = "";
        for (let i = 0; i < 3; ++i) {
            const beat = g.action === "hover" ? Score.pulse(t, .15*i) : 0;
            const y = 12 + (i - 1)*hinge;
            const end = 12 + (i - 1)*spread;
            const tip = 20.65 + (i === 1 ? 2.85 : .65)*h + 2*p - 3.7*r - (i === 2 ? 3*(1-h) : 0);
            leaves += "M" + pt(3.5 - p, y) + "h" + n(1.55 + 1.6*beat)
                    + "M" + pt(9.5 + .9*beat - 1.5*p - r, y)
                    + "Q" + pt(14 + p, y) + " " + pt(tip, end);
        }
        return leaves;
    }
    case "heart": {
        // One contour for outline, fill and the outgoing echo. The central
        // notch stays open on a 15 px row even during the wind-up.
        const breath = h * (.65 - .88*Math.cos(t*Math.PI*4)) - 1.1*p;
        const l = 4.25-breath, top = 5-1.24*breath;
        return "M12 " + n(20+.65*breath) + "C" + pt(10,19) + " " + pt(l,15) + " " + pt(l,10)
             + "C" + pt(l,top) + " " + pt(9.75,top-1.4) + " 12 7.6C"
             + pt(14.25,top-1.4) + " " + pt(24-l,top) + " " + pt(24-l,10)
             + "C" + pt(24-l,15) + " 14 19 12 " + n(20+.65*breath) + "Z";
    }
    case "play": {
        const flight = g.action === "hover" ? Score.takeoff(t) : 0;
        const velocity = Math.max(0, flight) / 5.5;
        const x = 7.35 + flight - 3*p + r;
        const a = n(x-3.2);
        return "M" + pt(x,5.15) + "q0 -1.85 1.6 -.92l11.1 6.63q1.85 1.14 0 2.28l-11.1 6.63q-1.6 .93 -1.6 -.92Z"
             + (velocity > .01 ? "M" + a + " 8h-" + n(6*velocity) + "v1.6H" + a
                + "ZM" + a + " 12h-" + n(9*velocity) + "v1.6H" + a
                + "ZM" + a + " 16h-" + n(6*velocity) + "v1.6H" + a + "Z" : "");
    }
    case "pause": {
        const a = g.action === "hover" ? Score.hop(t, 0) : 0;
        const b = g.action === "hover" ? Score.hop(t, .38) : 0;
        return tile(6, 3 - 5*a + 6*p, 5, 18 - 1.5*a - 6*p, 1.25)
             + tile(13, 3 - 5*b + 6*p, 5, 18 - 1.5*b - 6*p, 1.25)
             + (a > .23 ? tile(8.5-2*a, 21.3, 4*a, 1.5*a, .55*a) : "")
             + (b > .23 ? tile(15.5-2*b, 21.3, 4*b, 1.5*b, .55*b) : "");
    }
    case "timer": {
        if (!g.action) return "M10 2h4M12 14l3-3M12 6a8 8 0 1 0 0 16 8 8 0 0 0 0-16z";
        const angle = -.25 * Math.PI + 2.9 * p - 2.45 * r + 1.45 * g.choice;
        return "M10 " + n(2 + 1.9*g.choice - .8*p) + "h4M12 14L"
             + pt(12 + 4.24*Math.cos(angle), 14 + 4.24*Math.sin(angle)) + circle(12,14,8);
    }
    case "prev":
    case "next": {
        // The wedge and its stop are two pieces: wind back, catch, release.
        const sign = icon === "next" ? 1 : -1;
        const x = 12 + sign*(-7.9-2.1*h+3*p-1.4*r);
        const stop = 12 + sign*(7+1.9*h+2.7*p-1.85*r);
        return "M" + pt(x,5.65) + "q" + pt(0,-1.7) + " " + pt(1.55*sign,-.8)
             + "l" + pt(9.5*sign,6.15) + "q" + pt(1.5*sign,1) + " 0 2"
             + "l" + pt(-9.5*sign,6.15) + "q" + pt(-1.55*sign,.9) + " " + pt(-1.55*sign,-.8)
             + "Z" + tile(stop-1.45,3.95-.85*h+2*p,2.9,16.1+1.7*h-4*p,1.4);
    }
    case "shuffle": {
        // Leave a cut of negative space at the crossover: two independent tapes.
        const gap = 5.8+1.3*h-1.7*p;
        const upper = 12-gap, lower = 12+gap;
        const tip = 21-2.8*h+1.1*p;
        return "M2.8 17.8H4Q6.7 17.8 " + pt(8.55+1.7*p,14.6) + "L" + pt(13.4,upper+2.95)
             + "Q15 " + n(upper) + " 17 " + n(upper) + "H" + n(tip) + "m-3.1 -3.2 3.1 3.2-3.1 3.2"
             + "M2.8 6.2H4Q6.8 6.2 " + pt(8.3,9.3+h) + "M" + pt(13.1+1.2*h,lower-3)
             + "Q14.6 " + n(lower) + " 17 " + n(lower) + "H" + n(tip) + "m-3.1 -3.2 3.1 3.2-3.1 3.2";
    }
    case "repeat":
    case "repeat-one": {
        const upper = 20.5-4.2*h+1.35*r, lower = 24-upper;
        return "M3.4 11Q3.4 6.35 8.1 6.35H" + n(upper) + "m-3.1 -3.2 3.1 3.2-3.1 3.2"
             + "M20.6 13Q20.6 17.65 15.9 17.65H" + n(lower) + "m3.1 -3.2-3.1 3.2 3.1 3.2"
             + (icon === "repeat-one" ? "M10.5 10.8l1.8 -1.1v4.7" : "");
    }
    case "volume":
    case "volume-low":
    case "volume-mute": {
        const y = 6.05-1.65*h+1.7*p-.8*r;
        const speaker = "M3.35 9.5H6.9L" + pt(11.55,y) + "Q12.6 " + n(y-.8) + " 12.6 "
                + n(y+.55) + "V" + n(23.45-y) + "Q12.6 " + n(24.8-y) + " 11.55 "
                + n(24-y) + "L6.9 14.5H3.35Q2.6 14.5 2.6 13.75V10.25Q2.6 9.5 3.35 9.5Z";
        if (icon === "volume-mute") {
            const a = 2.34 + h - .93*p - 1.35*r;
            return speaker + "M" + pt(18.8-a,12-a) + "l" + pt(2*a,2*a)
                + "M" + pt(18.8+a,12-a) + "l" + pt(-2*a,2*a);
        }
        const first = 15.95 + .8*h - .35*p - 1.15*r, second = 18.75 + 1.5*h - .3*p - 1.8*r;
        return speaker + ripple(first, 3.1+.8*h-p, 3.4+h)
             + (icon === "volume-low" ? "" : ripple(second,5.95+1.65*h-2*p,5.1-.5*p));
    }
    case "eq": {
        // Vertical stems and solid crossbars distinguish the mixer from settings.
        let bars = "";
        for (let i = 0; i < 3; ++i) {
            const sign = i === 1 ? -1 : 1;
            const beat = g.action === "hover" ? Score.pulse(t,.15*i) : 0;
            const at = [8.3,15.4,10.15][i]+sign*(5.2*beat+1.9*p-3*r), x = 5.05+6.95*i;
            bars += "M" + pt(x,3) + "V" + n(at-2.7) + "M" + pt(x,at) + "V21M" + pt(x-2.15,at) + "h4.3";
        }
        return bars;
    }
    case "sleep": {
        // A resting eyelid wakes, blinks shut, then settles on dismissal.
        // This is distinct from the stopwatch used by the sleep menu.
        const lid = 15.7 - 8.3*h + 2.65*p - 1.85*r;
        const lash = 3.4 - 1.9*h + p;
        return "M3 10Q12 " + n(lid+2.3) + " 21 10"
             + "M6.7 " + n(10+(lid-7.7)*.3267) + "l-2 " + n(lash)
             + "M12 " + n((12.3+lid)/2) + "v" + n(lash+.95)
             + "M17.3 " + n(10+(lid-7.7)*.3267) + "l2 " + n(lash);
    }
    case "clock": {
        const angle = 2.7*p - 2.5*r + 1.75*h;
        return circle(12,12,8.75) + "M" + pt(12+4.55*Math.sin(angle),12-4.55*Math.cos(angle))
             + "L12 12l3.1 1.95";
    }
    }
    return fallback;
}

function tools(icon, g) {
    const h = g.approach, p = g.press, r = g.release;
    switch (icon) {
    case "settings": {
        const travel = 6*h + 2*p - 1.9*r;
        const a = 8+travel, b = 16-travel;
        return "M2.65 7.2H" + n(a-2.55) + circle(a,7.2,2.55) + "M" + pt(a+2.55,7.2) + "H21.35"
             + "M2.65 16.8H" + n(b-2.55) + circle(b,16.8,2.55) + "M" + pt(b+2.55,16.8) + "H21.35";
    }
    case "sliders-horizontal": {
        let channels = "";
        for (let i=0; i<3; ++i) {
            const beat = g.action === "hover" ? Score.pulse(g.phase,.15*i) : 0;
            const x = [8,15.6,10.5][i]+(i===1?-1:1)*(4.15*beat+2.4*p-1.45*r);
            const y = 5+7*i;
            channels += "M" + pt(3,y) + "H" + n(x-1.8) + circle(x,y,1.8)
                      + "M" + pt(x+1.8,y) + "H21";
        }
        return channels;
    }
    case "palette": {
        const scoop = 1.55*h - 1.2*p - 2.45*r;
        return "M12.25 2.85C6.7 2.85 2.65 6.75 2.65 12.05S6.85 21.1 11.6 21.1"
             + "C14.8 21.1 15.3 19.7 " + pt(14.25+scoop,18.1)
             + "Q" + pt(12.5+scoop,15.65) + " 16.25 15.35C24.4 14.9 21.6 2.85 12.25 2.85Z"
             + dot(7-h,11.4+p) + dot(10.4,7.25-h) + dot(15+h,7.75+p) + dot(8.9,16.1+h);
    }
    case "wifi": {
        const d = 1.9*h-2*p+.9*r;
        return "M" + pt(2.5-.4*h,8-d) + "q" + pt(9.5+.4*h,-8.2) + " " + pt(19+.8*h,0)
             + "M5.65 " + n(12-.62*d) + "q6.35 -5.55 12.7 0M8.8 " + n(15.95-.35*d)
             + "q3.2 -2.7 6.4 0" + dot(12,19.7+h);
    }
    case "radio": {
        const shift = 1.25*h-1.7*p+.8*r;
        return ripple(4.9-shift,7.1+h,-5.5) + ripple(8.2-.55*shift,4.25+.5*h,-3.35)
             + ripple(15.8+.55*shift,4.25+.5*h,3.35) + ripple(19.1+shift,7.1+h,5.5)
             + circle(12,12,.52+.7*p);
    }
    case "scan": {
        const y = 12 + 5.55*g.wave*Math.sin(2*Math.PI*g.phase+2*p) + 2*h;
        return corners(3.5+.85*p, 4) + "M" + pt(6.6-.9*h,y) + "h" + n(10.8+1.8*h);
    }
    case "refresh": {
        const x = 19.85-1.7*h+1.1*p;
        return "M" + pt(x,10.8) + "C18.6 2.65 8.65 .4 4.5 7.25C.25 14.4 7.1 23 15 19.8"
             + "Q17.1 19.1 " + pt(18.85+h,16.35-2*p)
             + "M" + pt(x+1.15,5.35) + "l-1.15 5.45-5.2-1.05";
    }
    case "sync": {
        const y = 10.2 - 2.4*h + 1.8*r;
        return "M3.05 10.25C4.55 2.6 16.4 .75 20.2 " + n(y)
             + "M15.3 " + n(y) + "h4.9v-4.9M20.95 13.75C19.45 21.4 7.6 23.25 3.8 "
             + n(24-y) + "M8.7 " + n(24-y) + "H3.8v4.9";
    }
    case "moon": {
        // The inside curve waxes; the outside contour remains the anchor.
        const phase = 2.25*h - 3.35*p;
        return "M10.1 3.3C.6 4.65 .55 18.75 10.15 20.6Q17.55 22.05 20.65 14.7C"
             + pt(13.9+phase,16.05+phase) + " " + pt(8.6+phase,10.15+phase) + " 10.1 3.3Z";
    }
    case "sun": {
        let sun = circle(12,12,4+.55*h-.7*p);
        for (let i=0; i<8; ++i) {
            const a = Math.PI*i/4, x = Math.cos(a), y = Math.sin(a);
            const length = 9.85 + (i%2 ? -1.2 : 1.5)*h - p;
            const start = 7.1 + h - 1.9*p;
            sun += "M" + pt(12+x*start,12+y*start) + "L" + pt(12+x*length,12+y*length);
        }
        return sun;
    }
    case "sparkle": {
        const tall = 9.65 + h - 2.35*p - 2.75*r;
        const wide = 8.65 - 1.3*h + 1.25*p - 2*r;
        return "M" + pt(12,12-tall) + "Q13.05 10.8 " + pt(12+wide,12)
             + "Q13.05 13.2 " + pt(12,12+tall) + "Q10.95 13.2 " + pt(12-wide,12)
             + "Q10.95 10.8 " + pt(12,12-tall) + "Z";
    }
    }
    return fallback;
}

// Keep the arrow direction readable, even on manual scrub and quick reversal.
function route(icon, g) {
    const h = g.approach, p = g.press, r = g.release;
    const lean = 2.05*h-2.2*p+1.8*r;
    switch (icon) {
    case "arrow-left": {
        const left = 3.8-lean;
        return "M" + pt(20.6-.5*lean,12) + "H" + n(left)
             + "M" + pt(10.8-.35*lean,5.05) + "L" + pt(left,12) + "L" + pt(10.8-.35*lean,18.95);
    }
    case "chevron-left":
    case "chevron-right": {
        const sign = icon === "chevron-right" ? 1 : -1;
        const tip = 12+sign*(3.55+1.65*lean), tail = 12+sign*(-3.05+.65*lean);
        return "M" + pt(tail,5.65) + "L" + pt(tip,12) + "L" + pt(tail,18.35);
    }
    case "chevron-down":
        return "M5.65 " + n(9.05+h+1.7*p-1.1*r) + "L12 " + n(15.45+3.5*h-8.7*p-4.8*r)
             + "L18.35 " + n(9.05+h+1.7*p-1.1*r);
    case "expand": return corners(3.5-1.9*h+2.4*p-1.3*r, 4.9-.7*h+p);
    case "floating": {
        const lift = 2.1*h-1.9*p+1.3*r;
        return tile(3-.55*h,4.75-lift,18+1.1*h,11.7,2.25)
             + "M12 " + n(16.45-lift) + "V20M8.75 20h6.5";
    }
    case "more": {
        let dots = "";
        for (let i=0; i<3; ++i) {
            const hop = g.action === "hover" ? 4.5*Score.pulse(g.phase,.15*i) : 0;
            const x = 12+(i-1)*(6.55-2*p+1.45*r);
            const y = 12-hop+(i===1 ? 3*p-3*r : -2.2*p+2.2*r);
            dots += circle(x,y,.63+.18*g.wave);
        }
        return dots;
    }
    case "plus":
        return "M12 " + n(4.5-2.1*h+3*p-r) + "V" + n(19.5+2.1*h-3*p+r)
             + "M" + pt(4.5+1.25*h-1.6*p,12) + "H" + n(19.5-1.25*h+1.6*p);
    }
    return fallback;
}

function system(icon, g) {
    const h = g.approach, p = g.press, r = g.release;
    switch (icon) {
    case "close": {
        const a = 6-1.8*h+1.6*p, b = 6+1.1*h-1.55*p;
        return "M" + pt(a,a) + "L" + pt(24-a,24-a) + "M" + pt(24-b,b) + "L" + pt(b,24-b);
    }
    case "minimize": {
        const y = 12+3.4*h+6.9*p;
        return "M" + pt(4.8+1.8*h+2.4*p,y) + "H" + n(19.2-1.8*h-2.4*p);
    }
    case "maximize": {
        const d = 2*h-2.2*p+1.25*r;
        return tile(5-d,5-d,14+2*d,14+2*d,1.4);
    }
    case "restore": {
        const d = 1.45*h-1.7*p;
        return tile(4.5-d,8.35+d,11.25,11.25,1.6)
             + "M" + pt(8.3+d,5.35-d) + "q0 -1.2 1.3 -1.2h8.65q1.6 0 1.6 1.6v8.6q0 1.25 -1.2 1.25";
    }
    }
    return fallback;
}

function actions(icon, g) {
    const h = g.approach, p = g.press, r = g.release;
    switch (icon) {
    case "trash": {
        const lift = 4.4*h - 1.8*p + 1.35*r;
        return "M3.6 7.5L" + pt(20.4,7.5-lift)
             + "M8.8 " + n(7.5-.31*lift) + "v-2.1q0 -1.1 1.1 -1.1"
             + "l" + pt(4.2,-.25*lift) + "q1.1 0 1.1 1.1v2.1"
             + "M5.7 8.1L6.6 18.9Q6.8 20.5 8.6 20.5H15.4Q17.2 20.5 17.4 18.9L18.3 8.1"
             + "M10.05 " + n(11.4+3*p-2.5*r) + "V16.9M13.95 " + n(11.4+3*p-2.5*r) + "V16.9";
    }
    case "edit": {
        const x = 3.9+3.45*h+7.8*p-1.3*r, y = 20.1-2*h-3.1*r;
        return "M" + pt(x,y) + "l.95 -4.45L" + pt(15.75+1.6*h,4.35-1.1*p)
             + "q1.05 -1.05 2.1 0l2 2q1.05 1.05 0 2.1L" + pt(x+4.45,y-.95)
             + "ZM" + pt(13.7+1.9*h,6.5-1.15*p) + "l4 4"
             + (g.wave>.03 ? "M3.9 20.1H" + n(3.9+8.4*h+7.65*p+4.5*r) : "");
    }
    case "check": {
        const turn = 9.1 + 1.9*h - p;
        return "M" + pt(3.9+2*h,12.3+p) + "L" + pt(turn,17.4+2*p)
             + "L" + pt(20.2-3.1*h+1.35*p,6.2+4.3*h-2.7*p);
    }
    case "external": {
        const flight = 1.65*h-2.5*p;
        return "M10.35 6H6.8Q4 6 4 8.8V17.2Q4 20 6.8 20H15.2Q18 20 18 17.2V13.65"
             + "M" + pt(13.65+flight,4.15-flight) + "h6.2v6.2M" + pt(19.85+flight,4.15-flight)
             + "L" + pt(10.2+.45*flight,13.8-.45*flight);
    }
    case "upload":
    case "download": {
        const up = icon === "upload";
        const d = (up ? -1 : 1)*(1.75*h + 2.6*p - 1.4*r);
        const y = (up ? 3.7 : 15.85) + d;
        return "M" + pt(12,(up?15.85:3.7)+d) + "V" + n(y)
             + "M" + pt(6.9,y+(up?5.1:-5.1)) + "L" + pt(12,y) + "L" + pt(17.1,y+(up?5.1:-5.1))
             + "M4 17.75Q4 20.5 6.6 20.5Q12 " + n(20.5+4.1*p-2.25*r) + " 17.4 20.5Q20 20.5 20 17.75";
    }
    case "star": {
        let star = "";
        for (let i=0; i<10; ++i) {
            const radius = i%2 ? 4.95+.9*p-.7*h : 9.95+1.15*h-1.75*p;
            const angle = Math.PI*(i/5-.5);
            star += (i ? "L" : "M") + pt(12+radius*Math.cos(angle),12.65+radius*Math.sin(angle));
        }
        return star + "Z";
    }
    }
    return fallback;
}

function signals(icon, g) {
    const h = g.approach, p = g.press, r = g.release;
    switch (icon) {
    case "info":
        return circle(12,12,9.15) + "M10.75 " + n(11.05+1.9*p-1.2*r)
             + "h1.5V16.6" + dot(12.15,7.4-1.85*h+1.85*p-1.2*r);
    case "warning":
        return "M10.55 4.55Q12 2.2 13.45 4.55L21 17.55Q22.4 20.1 19.5 20.1H4.5"
             + "Q1.6 20.1 3 17.55ZM12 " + n(8.9-1.45*h+1.3*p) + "V" + n(12.7-.8*h+p)
             + dot(12,16.45-1.5*h+.8*p);
    case "mood":
    case "discord": {
        // Generic conversation badge, not an external service's logo.
        const chat = icon === "discord";
        const face = chat ? "M6.9 3.25H17.1Q21.05 3.25 21.05 7.2V13.15Q21.05 17.1 17 17.1H10.75L5.6 20.75V16.9Q2.95 16.1 2.95 13.15V7.2Q2.95 3.25 6.9 3.25Z"
                          : circle(12,12,9.35);
        const eye = chat ? 8.35 : 10.05, smile = chat ? 12.15 : 14.7;
        return face + dot(8.55,eye-1.5*p) + "M" + pt(15.45-1.5*h,eye) + "h" + n(.23+2.3*h)
             + "M" + pt(8.85,smile) + "Q12 " + n(smile+2.65+2.2*h-1.85*p) + " 15.15 " + smile;
    }
    }
    return fallback;
}

function draw(icon, score) {
    switch (families[icon]) {
    case "collection": return collection(icon, score);
    case "deck": return deck(icon, score);
    case "tools": return tools(icon, score);
    case "route": return route(icon, score);
    case "system": return system(icon, score);
    case "actions": return actions(icon, score);
    case "signals": return signals(icon, score);
    default: return fallback;
    }
}
