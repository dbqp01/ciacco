#![windows_subsystem = "windows"]
mod transport;
use macroquad::prelude::*;
use transport::Transport;

const SONGS: [(&str, &str, &[u8]); 3] = [
    (
        "Flores",
        "Collage",
        include_bytes!("../../mock/assets/cover-09.webp"),
    ),
    (
        "Pastel Room",
        "Midnight Garden",
        include_bytes!("../../mock/assets/cover-04.webp"),
    ),
    (
        "Lofi Window",
        "Nube",
        include_bytes!("../../mock/assets/cover-06.webp"),
    ),
];
const LINES: [[&str; 8]; 3] = [
    [
        "Guardé la tarde en un papel",
        "Y el ruido de la ciudad",
        "Se fue apagando en el jardín",
        "Donde crecen las flores",
        "Vuelve a temblar la luz",
        "Y entre las hojas del balcón",
        "Queda un poco de sol",
        "Para cuando vuelvas tú",
    ],
    [
        "La habitación se tiñe de azul",
        "Se queda el día en el mantel",
        "Un poco de café",
        "Un poco de silencio",
        "La calle empieza a despertar",
        "Un gato cruza el corredor",
        "Y en el cristal se va",
        "La última estrella",
    ],
    [
        "Llueve despacio en la estación",
        "Las luces bailan en el tren",
        "Se empaña mi ventana",
        "Dibujo un mapa al revés",
        "Un río que lleva tu nombre",
        "Un puente de papel",
        "La noche sobre los tejados",
        "Y el cielo por volver",
    ],
];

fn conf() -> Conf {
    let portrait = std::env::args().any(|arg| arg == "--portrait");
    Conf {
        window_title: "Ciacco   /   Mock Rust · Sin audio".into(),
        window_width: if portrait { 420 } else { 1120 },
        window_height: if portrait { 820 } else { 700 },
        ..Default::default()
    }
}
fn clock(sec: f32) -> String {
    format!("{}:{:02}", sec as u32 / 60, sec as u32 % 60)
}
fn tint(a: f32) -> Color {
    Color::new(1., 0.97, 1., a)
}
fn hit(x: f32, y: f32, w: f32, h: f32) -> bool {
    let (mx, my) = mouse_position();
    Rect::new(x, y, w, h).contains(vec2(mx, my))
}
fn text(font: &Font, s: &str, x: f32, y: f32, size: f32, c: Color) {
    draw_text_ex(
        s,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size: size.max(1.).round() as u16,
            color: c,
            ..Default::default()
        },
    );
}
fn art(bytes: &[u8]) -> Texture2D {
    let mut img = ::image::load_from_memory(bytes).unwrap().to_rgba8();
    let (w, h) = img.dimensions();
    for (x, y, p) in img.enumerate_pixels_mut() {
        let dx = (14. - x.min(w - 1 - x) as f32).max(0.);
        let dy = (14. - y.min(h - 1 - y) as f32).max(0.);
        p[3] = (255. * (14.5 - dx.hypot(dy)).clamp(0., 1.)) as u8;
    }
    Texture2D::from_rgba8(w as u16, h as u16, img.as_raw())
}
fn backdrop(i: usize) -> Texture2D {
    let mut pixels = Vec::new();
    let rgb = [[91., 49., 83.], [93., 60., 68.], [104., 73., 45.]][i];
    for y in 0..256 {
        for x in 0..384 {
            let u = x as f32 / 384.;
            let v = y as f32 / 256.;
            let glow = (-5. * (u - 0.25).powi(2) - 3. * (v - 0.25).powi(2)).exp();
            let blue = (-7. * (u - 0.86).powi(2) - 6. * (v - 0.77).powi(2)).exp();
            for (j, k) in rgb.iter().enumerate() {
                pixels.push((10. + k * glow + [19., 15., 35.][j] * blue) as u8)
            }
            pixels.push(255);
        }
    }
    Texture2D::from_rgba8(384, 256, &pixels)
}
fn picture(t: &Texture2D, x: f32, y: f32, w: f32, h: f32) {
    draw_texture_ex(
        t,
        x,
        y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(w, h)),
            ..Default::default()
        },
    )
}
fn font(name: &str) -> Font {
    let root = std::env::var_os("WINDIR").expect("Windows");
    let data = std::fs::read(std::path::Path::new(&root).join("Fonts").join(name))
        .expect("Fuente Segoe UI");
    load_ttf_font_from_bytes(&data).unwrap()
}
#[macroquad::main(conf)]
async fn main() {
    let regular = font("segoeui.ttf");
    let bold = font("segoeuib.ttf");
    let icons = font("segmdl2.ttf");
    let covers = SONGS.map(|s| art(s.2));
    let bg = [0, 1, 2].map(backdrop);
    let mut t = Transport {
        index: 0,
        pos: 76.5,
        playing: false,
        repeat: false,
    };
    let mut queue = false;
    let mut liked = [false; 3];
    let mut dragging = false;
    let capture = std::env::args().any(|arg| arg == "--capture");
    let mut frame = 0;
    loop {
        let (w, h) = (screen_width(), screen_height());
        let small = w / h < 1.12;
        let s = if small {
            (w / 420.).min(h / 820.)
        } else {
            (w / 1120.).min(h / 700.)
        };
        if s <= 0. {
            next_frame().await;
            continue;
        }
        let (ox, oy) = (
            (w - if small { 420. } else { 1120. } * s) * 0.5,
            (h - if small { 820. } else { 700. } * s) * 0.5,
        );
        let (x, y, a) = if small {
            (ox + 85. * s, oy + 33. * s, 250. * s)
        } else {
            (ox + 98. * s, oy + 74. * s, 345. * s)
        };
        let (lx, ly) = if small {
            (ox + 34. * s, oy + 554. * s)
        } else {
            (ox + 555. * s, oy + 103. * s)
        };
        let cx = x + a / 2.;
        let bar = y + a + 102. * s;
        let cy = bar + 83. * s;
        let click = is_mouse_button_pressed(MouseButton::Left);
        let button = |bx: f32, by: f32| click && hit(bx - 21. * s, by - 22. * s, 42. * s, 44. * s);
        if (click && hit(cx - 34. * s, cy - 34. * s, 68. * s, 68. * s))
            || is_key_pressed(KeyCode::Space)
        {
            t.playing = !t.playing
        }
        for d in [-1, 1] {
            if button(cx + d as f32 * 67. * s, cy) {
                t.step(d)
            }
        }
        if button(x + a - 13. * s, y + a + 39. * s) {
            liked[t.index] = !liked[t.index]
        }
        if button(cx + 114. * s, cy) || is_key_pressed(KeyCode::R) {
            t.repeat = !t.repeat
        }
        if button(cx - 114. * s, cy) || is_key_pressed(KeyCode::Tab) {
            queue = !queue
        }
        if click && hit(x, bar - 12. * s, a, 24. * s) {
            dragging = true
        }
        dragging &= is_mouse_button_down(MouseButton::Left);
        if dragging {
            t.seek((mouse_position().0 - x) / a * t.duration())
        }
        for (key, dt) in [(KeyCode::Left, -5.), (KeyCode::Right, 5.)] {
            if is_key_pressed(key) {
                t.seek(t.pos + dt)
            }
        }
        if !dragging {
            t.tick(get_frame_time())
        }
        for i in 0..2 {
            let bx = lx + i as f32 * 82. * s;
            if click && hit(bx, ly - 25. * s, 70. * s, 38. * s) {
                queue = i == 1
            }
        }
        let i = t.index;
        let accent = [
            Color::from_hex(0xf2c2eb),
            Color::from_hex(0xffcfcb),
            Color::from_hex(0xffdbab),
        ][i];
        clear_background(BLACK);
        picture(&bg[i], 0., 0., w, h);
        picture(&covers[i], x, y, a, a);
        text(&bold, SONGS[i].0, x, y + a + 43. * s, 30. * s, WHITE);
        text(
            &regular,
            SONGS[i].1,
            x,
            y + a + 70. * s,
            18. * s,
            tint(0.72),
        );
        let icon = |glyph: &str, bx: f32, by: f32, n: f32, col: Color| {
            let size = (n * s).max(1.).round() as u16;
            let dim = measure_text(glyph, Some(&icons), size, 1.);
            text(
                &icons,
                glyph,
                bx - dim.width / 2.,
                by + dim.height / 2.,
                n * s,
                col,
            )
        };
        icon(
            if liked[i] { "\u{eb52}" } else { "\u{eb51}" },
            x + a - 13. * s,
            y + a + 39. * s,
            22.,
            if liked[i] { accent } else { WHITE },
        );
        let played = t.pos / t.duration() * a;
        draw_rectangle(x, bar, a, 4. * s, tint(0.22));
        draw_rectangle(x, bar, played, 4. * s, accent);
        draw_circle(x + played, bar + 2. * s, 5. * s, accent);
        text(
            &regular,
            &clock(t.pos),
            x,
            bar + 25. * s,
            14. * s,
            tint(0.8),
        );
        text(
            &regular,
            &clock(t.duration()),
            x + a - 30. * s,
            bar + 25. * s,
            14. * s,
            tint(0.8),
        );
        draw_circle(
            cx,
            cy,
            34. * s,
            if hit(cx - 30. * s, cy - 30. * s, 60. * s, 60. * s) {
                WHITE
            } else {
                accent
            },
        );
        icon(
            if t.playing { "\u{e769}" } else { "\u{e768}" },
            cx,
            cy,
            25.,
            BLACK,
        );
        icon("\u{e892}", cx - 67. * s, cy, 22., WHITE);
        icon("\u{e893}", cx + 67. * s, cy, 22., WHITE);
        icon(
            "\u{e8fd}",
            cx - 114. * s,
            cy,
            18.,
            if queue { accent } else { tint(0.7) },
        );
        icon(
            "\u{e8ed}",
            cx + 114. * s,
            cy,
            18.,
            if t.repeat { accent } else { tint(0.7) },
        );
        for (j, label) in ["Letra", "Cola"].iter().enumerate() {
            let bx = lx + j as f32 * 82. * s;
            let active = queue == (j == 1);
            text(
                &bold,
                label,
                bx,
                ly,
                18. * s,
                if active { WHITE } else { tint(0.5) },
            );
            if active {
                draw_rectangle(bx, ly + 11. * s, 41. * s, 3. * s, accent)
            }
        }
        if queue {
            for (j, song) in SONGS.iter().enumerate() {
                let by = ly + (40. + j as f32 * 67.) * s;
                picture(&covers[j], lx, by, 52. * s, 52. * s);
                text(
                    &bold,
                    song.0,
                    lx + 70. * s,
                    by + 21. * s,
                    18. * s,
                    if j == i { accent } else { WHITE },
                );
                text(
                    &regular,
                    song.1,
                    lx + 70. * s,
                    by + 44. * s,
                    15. * s,
                    tint(0.66),
                );
                if click && hit(lx, by, 320. * s, 55. * s) {
                    t.step(j as i32 - i as i32);
                    queue = false
                }
            }
        } else {
            let active = (t.pos / 6.) as i32;
            let radius = if small { 2 } else { 3 };
            for offset in -radius..=radius {
                let row = active + offset;
                if row < 0 || row as f32 * 6. >= t.duration() {
                    continue;
                }
                let line = LINES[i][row as usize % 8];
                let by = ly
                    + if small {
                        (138. + offset as f32 * 41.) * s
                    } else {
                        (265. + offset as f32 * 67.) * s
                    };
                let n = if small { 23. } else { 33. };
                let max_width = if small { 355. } else { 525. };
                let fs = (n * s)
                    .min(n * max_width * s / measure_text(line, Some(&bold), n as u16, 1.).width);
                let alpha = match offset.abs() {
                    0 => 1.,
                    1 => 0.6,
                    2 => 0.36,
                    _ => 0.17,
                };
                text(&bold, line, lx, by, fs, tint(alpha));
                if click && hit(lx, by - fs, max_width * s, fs + 6. * s) {
                    t.seek(row as f32 * 6.)
                }
            }
        }
        if capture && frame == 3 {
            get_screen_data().export_png("ciacco-mock.png");
            break;
        }
        frame += 1;
        next_frame().await
    }
}
