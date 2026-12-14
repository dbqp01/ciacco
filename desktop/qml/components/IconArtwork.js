.pragma library

// Drawn on the same 24-unit grid as Línea. Closed subpaths in Sólido are
// counterforms (odd-even): never paint a background over glass or cover art.
const disc = "M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19z";
const speaker = "M2.5 9h4L12 4q1-.8 1 .7v14.6q0 1.5-1 .7l-5.5-5h-4z";
const loop = "M2 11V9q0-4.5 5-4.5h9V1l6 5-6 5V7H7q-2.5 0-2.5 2v2z"
           + "M22 13v2q0 4.5-5 4.5H8V23l-6-5 6-5v4h9q2.5 0 2.5-2v-2z";
const heart = "M12 21C8 18 3 14.5 3 9.5 3 4.4 8.5 2 12 6.3 15.5 2 21 4.4 21 9.5 21 14.5 16 18 12 21Z";
const star = "M12 2 15.2 8 22 9.3 17.2 14.2 18.2 21 12 17.9 5.8 21 6.8 14.2 2 9.3 8.8 8Z";

function solid(icon, filled) {
    switch (icon) {
    case "home":
        return "M2.5 10.5 11 3q1-.9 2 0l8.5 7.5V12h-2v7q0 1.5-1.5 1.5h-4V14h-4v6.5H6Q4.5 20.5 4.5 19v-7h-2z";
    case "library":
        return "M3 4h5v16H3zM9.5 4h4v16h-4zM15 5l3.8-.8 3 15.2-3.8.8zM4 7h3v2H4z";
    case "artists":
        return "M9 3a4 4 0 1 0 0 8 4 4 0 1 0 0-8zM2 20q0-7 7-7t7 7zM15 5a3.3 3.3 0 1 1 0 5q1-2.5 0-5zM15.5 12q6-.6 6.5 5.5h-4.5q-.4-3.1-2-5.5z";
    case "genres":
        return "M3 4h8l10.5 10.5-7 7L3 10zM7.6 6.5a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 1 0 0-3.2z";
    case "arrow-left":
        return "M2 12 10.8 3.2 13 5.4 7.9 10.5H22v3H7.9l5.1 5.1-2.2 2.2z";
    case "palette":
        return "M12 2C6 2 2 6 2 12s4 10 9 10c4 0 0-5 4-5h2q5 0 5-5C22 6 18 2 12 2Z"
             + "M5 11h3v3H5zM8 6h3v3H8zM13 5h3v3h-3zM17 9h3v3h-3z";
    case "sliders-horizontal":
        return "M2 4h3V2h6v6H5V6H2zM13 4h9v2h-9zM2 11h9v2H2zM13 9h6v2h3v2h-3v2h-6zM2 18h5v-2h6v6H7v-2H2zM15 18h7v2h-7z";
    case "wifi":
        return "M1 7Q12-2 23 7l-2 2.5Q12 2 3 9.5zM5 12q7-6 14 0l-2 2.5q-5-4.5-10 0zM9 17q3-3 6 0l-3 4z";
    case "settings":
        return "M3 5h9v3H3zM14 4h5v1h2v3h-2v1h-5zM3 10.5h2v-1h5v5H5v-1H3zM12 10.5h9v3h-9zM3 16h7v-1h5v5h-5v-1H3zM17 16h4v3h-4z";
    case "search":
        return "M16.9 14.8 22 20l-2 2-5.3-5.1A8 8 0 1 1 16.9 14.8ZM10.3 5.3a5 5 0 1 0 0 10 5 5 0 1 0 0-10z";
    case "play":
        return "M5 4q0-2 1.8-1L21 11q1.5 1 0 2l-14.2 8Q5 22 5 20Z";
    case "pause":
        return "M5 4h5.5v16H5zM13.5 4H19v16h-5.5z";
    case "next":
        return "M3 4l12.5 8L3 20zM17 4h4v16h-4z";
    case "prev":
        return "M21 4 8.5 12 21 20zM3 4h4v16H3z";
    case "shuffle":
        return "M2 17h2q1 0 2-1.3l6-8.5Q13.5 5 16 5h1V2l6 4.5-6 4.5V8h-1q-1 0-2 1.3l-6 8.5Q6.5 20 4 20H2z"
             + "M2 5h2q3 0 5 3L7 10.5Q5.5 8 4 8H2zM12 16l2-2.5q1 3.5 3 3.5v-3l6 4.5-6 4.5v-3q-3 0-5-4z";
    case "repeat":
        return loop;
    case "repeat-one":
        return loop + "M9.5 10 12 8.7h1.3v6.6h-2V11l-1.8.8z";
    case "queue":
        return "M3 4h3v3H3zM9 4h12v3H9zM3 10.5h3v3H3zM9 10.5h12v3H9zM3 17h3v3H3zM9 17h12v3H9z";
    case "volume":
        return speaker + "M15 9l1.7-1.5q4 4.5 0 9L15 15q2.5-3 0-6zM18 6l1.6-1.5q7 7.5 0 15L18 18q5.2-6 0-12z";
    case "volume-low":
        return speaker + "M15.5 9l2-1.5q4 4.5 0 9l-2-1.5q2.5-3 0-6z";
    case "volume-mute":
        return speaker + "M15 9.6 16.5 8l2.5 2.5L21.5 8 23 9.6 20.6 12 23 14.4 21.5 16 19 13.5 16.5 16 15 14.4 17.4 12z";
    case "eq":
        return "M3 5h8v2H3zM13 3h3v2h5v2h-5v2h-3zM3 11h3V9h3v6H6v-2H3zM11 11h10v2H11zM3 17h10v2H3zM15 15h3v2h3v2h-3v2h-3z";
    case "moon":
        return "M11.5 2.5A9.5 9.5 0 1 0 21.5 14Q11 16.5 11.5 2.5z";
    case "sun":
        return "M12 6.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM11 1h2v4h-2zM11 19h2v4h-2zM1 11h4v2H1zM19 11h4v2h-4z"
             + "M3.3 5 5 3.3l2.3 2.3-1.7 1.7zM16.7 18.4l1.7-1.7 2.3 2.3-1.7 1.7zM16.7 5.6 19 3.3 20.7 5l-2.3 2.3zM3.3 19l2.3-2.3 1.7 1.7L5 20.7z";
    case "expand":
        return "M2 2h8v3H5v5H2zM14 2h8v8h-3V5h-5zM2 14h3v5h5v3H2zM19 14h3v8h-8v-3h5z";
    case "floating":
        return "M2 4h20v12h-8v2h3v2H7v-2h3v-2H2zM12 9v5h8V9z";
    case "close":
        return "M4 6l2-2 6 6 6-6 2 2-6 6 6 6-2 2-6-6-6 6-2-2 6-6z";
    case "minimize":
        return "M4 10.5h16v3H4z";
    case "maximize":
        return "M4 4h16v16H4zM7 9h10v8H7z";
    case "restore":
        return "M3 3h14v3H6v11H3zM8 8h13v13H8zM10.5 12h8v6.5h-8z";
    case "folder":
        return "M2.5 7V5q0-1 1-1H10l2 2h8q1.5 0 1.5 1.5V8h-11L9 7zM2.5 9h5.8l1.5 1h11.7v8q0 2-2 2h-15q-2 0-2-2z";
    case "refresh":
        return "M18 5.4 21 2v9h-9l4-3.7A6.5 6.5 0 1 0 18 14h3A9.5 9.5 0 1 1 18 5.4Z";
    case "scan":
        return "M3 3h6v3H6v3H3zM15 3h6v6h-3V6h-3zM3 15h3v3h3v3H3zM18 15h3v6h-6v-3h3zM2 10.5h20v3H2z";
    case "lyrics":
        return "M3 6q0-2 2-2h14q2 0 2 2v9q0 2-2 2h-9l-6 4v-4q-1 0-1-2zM7 8h10v2H7zM7 12h7v2H7z";
    case "sparkle":
        return "M11 2Q12 10 20 11 12 12 11 21 10 12 2 11 10 10 11 2ZM18 14l1.4 3L22 18l-2.6 1.1L18 22l-1.1-2.9L14 18l2.9-1z";
    case "heart":
        return filled ? heart : heart + "M12 17.4Q5.8 12.8 5.8 9.4c0-2.7 3.6-4.1 6.2.6 2.6-4.7 6.2-3.3 6.2-.6q0 3.4-6.2 8z";
    case "star":
        return filled ? star : star + "M12 7.4l1.5 3 3.2.5-2.3 2.4.5 3.3-2.9-1.5-2.9 1.5.5-3.3-2.3-2.4 3.2-.5z";
    case "more":
        return "M4.5 10a2 2 0 1 0 0 4 2 2 0 1 0 0-4zM12 10a2 2 0 1 0 0 4 2 2 0 1 0 0-4zM19.5 10a2 2 0 1 0 0 4 2 2 0 1 0 0-4z";
    case "chevron-left":
        return "M6 12l9-9 2.3 2.3-6.7 6.7 6.7 6.7L15 21z";
    case "chevron-right":
        return "M18 12 9 3 6.7 5.3 13.4 12l-6.7 6.7L9 21z";
    case "chevron-down":
        return "M12 18 3 9l2.3-2.3 6.7 6.7 6.7-6.7L21 9z";
    case "plus":
        return "M10.5 4h3v6.5H20v3h-6.5V20h-3v-6.5H4v-3h6.5z";
    case "trash":
        return "M3 5h6V3h6v2h6v2H3zM5 9h14l-1 12H6zM9 11h2v7H9zM13 11h2v7h-2z";
    case "edit":
        return "M3 21l1-6L14 5l5 5L9 20zM15.5 3.5l1-1q1-1 2 0l3 3q1 1 0 2l-1 1z";
    case "check":
        return "M2 12 4.5 9.5 9 14 19.5 3.5 22 6 9 19z";
    case "external":
        return "M12 3h9v9l-3.4-3.4-6.8 6.8-2.2-2.2 6.8-6.8zM3 5h6v3H6v10h10v-3h3v6H3z";
    case "music":
        return "M7 14.7V5l13-3v14a4 3.4 0 1 1-3-3.3V7L10 8.5V18a4 3.4 0 1 1-3-3.3z";
    case "album":
        return disc + "M12 8a4 4 0 1 0 0 8 4 4 0 1 0 0-8zM12 10.7a1.3 1.3 0 1 0 0 2.6 1.3 1.3 0 1 0 0-2.6z";
    case "timer":
        return "M9 1h6v2.5H9zM12 5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 1 0 0-17zM10 14l5.5-5.5 1.5 1.6-5.5 5.5z";
    case "clock":
    case "sleep":
        return disc + "M11 6h2v5.5l3.7 2.3-1.1 2L11 13z";
    case "info":
        return disc + "M10.6 6h2.8v2.7h-2.8zM10.6 10.4h2.8v7.5h-2.8z";
    case "warning":
        return "M11 3q1-1.5 2 0l9 16q1 1.5-1 1.5H3q-2 0-1-1.5zM11 9h2v5h-2zM11 16h2v2h-2z";
    case "upload":
        return "M4 10l8-8 8 8h-6.5v6h-3v-6zM3 18h18v3H3z";
    case "download":
        return "M4 9h6.5V3h3v6H20l-8 8zM3 18.5h18v3H3z";
    case "sync":
        return "M2 11a10 10 0 0 1 16.5-6.5L22 1v9h-9l3.5-3.5A7 7 0 0 0 5 11zM22 13a10 10 0 0 1-16.5 6.5L2 23v-9h9l-3.5 3.5A7 7 0 0 0 19 13z";
    case "discord":
        return "M2 4h20v14H9l-6 4v-4H2zM7 8h3v3H7zM14 8h3v3h-3zM7 12q5 4 10 0v2q-5 4-10 0z";
    case "list":
        return "M3 4h18v3H3zM3 10.5h18v3H3zM3 17h18v3H3z";
    case "grid":
        return "M3 3h8v8H3zM13 3h8v8h-8zM3 13h8v8H3zM13 13h8v8h-8z";
    case "radio":
        return "M4 3l2 2a10 10 0 0 0 0 14l-2 2A13 13 0 0 1 4 3ZM8 7l2 2a4 4 0 0 0 0 6l-2 2a7 7 0 0 1 0-10z"
             + "M20 3l-2 2a10 10 0 0 1 0 14l2 2a13 13 0 0 0 0-18zM16 7l-2 2a4 4 0 0 1 0 6l2 2a7 7 0 0 0 0-10zM12 10a2 2 0 1 0 0 4 2 2 0 1 0 0-4z";
    case "mood":
        return disc + "M7 8h3v3H7zM14 8h3v3h-3zM7 13q5 5 10 0v2.5q-5 5-10 0z";
    default:
        return disc;
    }
}

// Dúo: closed islands carry the tint under the outline. Open stems are
// deliberately separate subpaths. Shared ink keeps album-driven hues intact.
const cone = "M3 9.5h4L13 5v14l-6-4.5H3zM7 10v4";
const repeatRail = "M3 11V9M3 9q0-3 4-3M7 6h9M16 2l5 4-5 4zM21 13v2M21 15q0 3-4 3M17 18H8M8 22l-5-4 5-4z";
const dial = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z";

function duo(icon) {
    switch (icon) {
    case "home":
        return "M3 11l9-8 9 8zM5 11v9M5 20h14M19 20v-9M10 20v-5h4v5z";
    case "library":
        return "M3 5h5v15H3zM11 5v15M14 5l4-1 3 15-4 1zM4 9h3";
    case "artists":
        return "M9 4a3.5 3.5 0 1 0 0 7 3.5 3.5 0 1 0 0-7zM2.5 20q.6-6 6.5-6t6.5 6zM16 5a3 3 0 0 1 0 6M17 13q4 1 4.5 5";
    case "genres":
        return "M3.5 4h7.7L21 14l-7 7L3.5 11zM8 7a1.4 1.4 0 1 0 0 2.8 1.4 1.4 0 0 0 0-2.8zM10 14l4-4";
    case "arrow-left":
        return "M3 12l8-7v14zM11 12h10";
    case "palette":
        return "M3 12a9 9 0 1 1 18 0q0 4-5 4t-4 5q-9 0-9-9Z"
             + "M6 11h1v1H6zM9 7h1v1H9zM14 6.5h1v1h-1zM17 10h1v1h-1z";
    case "sliders-horizontal":
        return "M3 5h2M10 5h11M5 3h5v4H5zM3 12h11M19 12h2M14 10h5v4h-5zM3 19h4M12 19h9M7 17h5v4H7z";
    case "wifi":
        return "M2 8q10-8 20 0l-2.5 3q-7.5-6-15 0zM7 14q5-4 10 0M10 17q2-1.5 4 0l-2 3z";
    case "settings":
        return "M3 7h9M17 7h4M12 7a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0zM3 16h4M12 16h9M7 16a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0z";
    case "search":
        return "M10.5 3a7.5 7.5 0 1 0 0 15 7.5 7.5 0 1 0 0-15zM6.5 10A4 4 0 0 1 10 6.5M16 16l5 5";
    case "play":
        return "M6 4q0-1 1-.5L20 11q1.5 1 0 2L7 20.5Q6 21 6 20Z";
    case "pause":
        return "M5 5q0-1 1-1h3q1 0 1 1v14q0 1-1 1H6q-1 0-1-1zM14 5q0-1 1-1h3q1 0 1 1v14q0 1-1 1h-3q-1 0-1-1z";
    case "next":
        return "M4 5l11 7-11 7zM19 5v14";
    case "prev":
        return "M20 5 9 12l11 7zM5 5v14";
    case "shuffle":
        return "M2 18h2M4 18q2 0 4-3M8 15l4-6M12 9q2-3 4-3M16 2l5 4-5 4zM2 6h2M4 6q2 0 4 3M12 15q2 3 4 3M16 14l5 4-5 4z";
    case "repeat":
        return repeatRail;
    case "repeat-one":
        return repeatRail + "M10.5 10l2-1M12.5 9v6";
    case "queue":
        return "M3 4h3v3H3zM3 10.5h3v3H3zM3 17h3v3H3zM10 5.5h11M10 12h11M10 18.5h11";
    case "volume":
        return cone + "M16 9a4 4 0 0 1 0 6M18.5 6.5a7.5 7.5 0 0 1 0 11";
    case "volume-low":
        return cone + "M16.5 9a4 4 0 0 1 0 6";
    case "volume-mute":
        return cone + "M16 9.5l5 5M21 9.5l-5 5";
    case "eq":
        return "M4 8h3v12H4zM10.5 4h3v16h-3zM17 11h3v9h-3zM4 4h3M17 7h3";
    case "moon":
        return "M10 3a9 9 0 1 0 11 11Q10 16 10 3zM17 3l1 3 3 1-3 1-1 3-1-3-3-1 3-1z";
    case "sun":
        return "M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1 1M18 18l1 1M5 19l1-1M18 6l1-1";
    case "expand":
        return "M3 9V3h6zM15 3h6v6zM3 15v6h6zM15 21h6v-6z";
    case "floating":
        return "M3 5h18v11H3zM12 10h6v4h-6zM12 16v4M8 20h8";
    case "close":
        return "M5 6l1-1 13 13-1 1zM5 19l5-5M14 10l5-5";
    case "minimize":
        return "M4 11h16v2H4z";
    case "maximize":
        return "M4 4h16v16H4zM4 8h16";
    case "restore":
        return "M8 8h12v12H8zM4 15V4M4 4h11M8 12h12";
    case "folder":
        return "M3 9V6q0-1 1-1M4 5h6M10 5l2 2M12 7h7q2 0 2 2M3 9h18v9q0 1-1 1H4q-1 0-1-1z";
    case "refresh":
        return "M18 7A8.5 8.5 0 1 0 20 15 8.5 8.5 0 1 1 18 7M21 4v7h-7z";
    case "scan":
        return "M4 8V4M4 4h4M16 4h4M20 4v4M20 16v4M20 20h-4M8 20H4M4 20v-4M4 10.5h16v3H4z";
    case "lyrics":
        return "M4 4h16v12H9l-5 4zM8 8.5h8M8 12h5";
    case "sparkle":
        return "M11 3l2.5 6.5L20 12l-6.5 2.5L11 21l-2.5-6.5L2 12l6.5-2.5zM19 3v4M17 5h4";
    case "heart":
        return "M12 20C10 19 3.5 15 3.5 9.5A4.6 4.6 0 0 1 12 7a4.6 4.6 0 0 1 8.5 2.5C20.5 15 14 19 12 20z";
    case "star":
        return "M12 3l3 5.8 6 .7-4.5 4.6 1.1 6.3-5.6-3-5.6 3 1.1-6.3L3 9.5l6-.7z";
    case "more":
        return "M3 10.5h3v3H3zM10.5 10.5h3v3h-3zM18 10.5h3v3h-3z";
    case "chevron-left":
        return "M7 12l8-7-3 7 3 7z";
    case "chevron-right":
        return "M17 12 9 5l3 7-3 7z";
    case "chevron-down":
        return "M12 17 5 9l7 3 7-3z";
    case "plus":
        return "M10.5 4h3v16h-3zM4 12h6.5M13.5 12H20";
    case "trash":
        return "M5.5 7h13l-1 13h-11zM3 7h18M9 7V4h6v3M10 11v5M14 11v5";
    case "edit":
        return "M4 20l1-5L16 4l4 4L9 19zM13 7l4 4M5 15l4 4";
    case "check":
        return "M3 12l6 4L20 5 9 19z";
    case "external":
        return "M14 4h6v6zM17 7l-7 7M18 13v7M18 20H4M4 20V6M4 6h6";
    case "music":
        return "M8 18V9M20 7v9M8 9l12-2V3L8 5zM8 18a2.8 2.8 0 1 0-5.6 0 2.8 2.8 0 1 0 5.6 0zM20 16a2.8 2.8 0 1 0-5.6 0 2.8 2.8 0 1 0 5.6 0z";
    case "album":
        return dial + "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7zM12 12h.1M6.3 10q.9-2.8 3.7-3.7M17.7 14q-.9 2.8-3.7 3.7";
    case "timer":
        return "M9 2h6M12 5.5a8 8 0 1 0 0 16 8 8 0 1 0 0-16zM12 9v5l3-3z";
    case "clock":
    case "sleep":
        return dial + "M12 6v6M12 12l4 2";
    case "info":
        return dial + "M10.5 11H12M12 11v5M10 16h4M12 7.5h.1";
    case "warning":
        return "M12 3l10 17H2zM12 9v5M12 17h.1";
    case "upload":
        return "M12 3l6 7H6zM12 10v6M4 17v3h16v-3";
    case "download":
        return "M12 3v7M6 10h12l-6 6zM4 17v3h16v-3";
    case "sync":
        return "M4 11A8 8 0 0 1 18 6 8 8 0 0 0 4 11M21 3v6h-6zM20 13A8 8 0 0 1 6 18 8 8 0 0 0 20 13M3 21v-6h6z";
    case "discord":
        return "M3 5h18v12H9l-5 4v-4H3zM8 9h.2M16 9h.2M8 12q4 4 8 0";
    case "list":
        return "M4 4h16v3H4zM4 12h16M4 18h16";
    case "grid":
        return "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z";
    case "radio":
        return "M12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 1 0 0-5zM7 7.5q-4 4.5 0 9M17 7.5q4 4.5 0 9M4.5 4.5q-7 7.5 0 15M19.5 4.5q7 7.5 0 15";
    case "mood":
        return dial + "M8.5 10h.2M15.5 10h.2M8 14h8q-4 6-8 0z";
    default:
        return dial;
    }
}
