use ciacco_core::contracts::{LoopMode, SleepTimerMode};
use ciacco_core::integrations::lyrics::{LyricsResolution, LyricsRestriction};
use ciacco_core::models::{LyricWord, LyricsLine, LyricsResult, LyricsSource};

use crate::gfx::{Align, Color, FontFace, Renderer, Weight};
use crate::layout::{Rect, ShellLayout};
use crate::theme::{hsl_color, raster_pixels, readable_ink, vivid_accent, RADIUS_MD, RADIUS_SM};

use super::common::{
    border, ellipsis, format_duration, icon, icon_stroked, text, text_centered,
    text_centered_tracked, text_face, text_face_centered, text_face_tracked,
};
use super::{icons, ControlId, CoverLookup, ViewModel};

pub const TABS: [&str; 3] = ["Letra", "Cola", "Artista"];
const TAB_WIDTHS: [f32; 3] = [50.0, 48.0, 58.0];
const TAB_GAP: f32 = 2.0;
const TAB_HEIGHT: f32 = 34.0;
const META_HEIGHT: f32 = 89.0;
const CONTROLS_HEIGHT: f32 = 135.0;
const QUEUE_ROW_HEIGHT: f32 = 50.0;
const QUEUE_ROW_SPACING: f32 = 2.0;
const QUEUE_ROW_PITCH: f32 = QUEUE_ROW_HEIGHT + QUEUE_ROW_SPACING;
const REACTION_BUTTON: f32 = 36.0;
const REACTION_WIDTH: f32 = 80.0;
const REACTION_HEIGHT: f32 = 40.0;
const REACTION_INSET: f32 = 4.0;
const ICON_BUTTON_STROKE: f32 = 2.15;
const NP_COVER_RADIUS: f32 = 14.0;
const QUEUE_COVER_RADIUS: f32 = 8.0;
const PLAY_SIZE: f32 = 64.0;
const TRANSPORT_BUTTON: f32 = 44.0;
const SHUFFLE_OFFSET: f32 = 126.0;
const STEP_OFFSET: f32 = 68.0;
const ACTION_BUTTON: f32 = 36.0;
const ACTION_ROW_WIDTH: f32 = 254.0;
const ACTION_ICON_SIZE: f32 = 17.0;
const LYRICS_INSET: f32 = 24.0;
const LYRICS_TOP_OFFSET: f32 = 46.0;
const LYRICS_WEIGHT: Weight = Weight::Numeric(650);
const LYRICS_TRACKING: f32 = -0.55;
const LYRIC_BLUR_MIN_RADIUS: f32 = 0.35;
// Match the variance of the previous symmetric seven-tap grid so the
// Gaussian blur keeps the same optical softness without its comb pattern.
const LYRIC_BLUR_SIGMA_FACTOR: f32 = 0.469_35;
const LYRIC_BLUR_PADDING_SIGMAS: f32 = 3.0;
// El desenfoque de los versos inactivos es de baja frecuencia: rasterizar la
// capa a media resolución reduce a la cuarta parte su memoria y el coste del
// pase gaussiano. `ensure_blurred_layer` compensa la sigma física.
const LYRIC_BLUR_RESOLUTION: f32 = 0.5;
const LYRIC_BLUR_SLOTS: [&str; 10] = [
    "np_lyrics_blur_0",
    "np_lyrics_blur_1",
    "np_lyrics_blur_2",
    "np_lyrics_blur_3",
    "np_lyrics_blur_4",
    "np_lyrics_blur_5",
    "np_lyrics_blur_6",
    "np_lyrics_blur_7",
    "np_lyrics_blur_8",
    "np_lyrics_blur_9",
];
// QML places the focused delegate at `focusBand - height * .13`. DirectWrite
// paints the first baseline a few DIPs below that box, so compensate the ink
// only at draw time and keep lens distances anchored to the QML layout.
const LYRICS_DRAW_OFFSET: f32 = 4.6;
// QML's `lineHeight: 1.3` only shapes the unbroken fallback. Wrapped rows take
// the font's natural line box (~1.35 em), which also drives the row pitch.
const LYRICS_LINE_FACTOR: f32 = 1.35;
// QML stacks the 35 dp title line, a 6 dp gap, the 20 dp artist row and its
// 6 dp gap before the album row. DirectWrite paints the smaller ink higher in
// its boxes, so the visible rows need these measured offsets to line up.
const ARTIST_ROW_OFFSET: f32 = 45.4;
const ALBUM_ROW_OFFSET: f32 = 70.6;

pub struct NowGeometry {
    pub body: Rect,
    pub hero: Rect,
    pub pane: Rect,
    pub cover: Rect,
    pub rest_gain: f32,
    pub meta: Rect,
    pub title: Rect,
    pub shuffle: Rect,
    pub previous: Rect,
    pub play: Rect,
    pub next: Rect,
    pub repeat: Rect,
    pub seek: Rect,
    pub settings_button: Rect,
    pub volume_slider: Rect,
    pub volume_icon: Rect,
    pub controls: Rect,
    pub sleep_button: Rect,
    pub ambient_button: Rect,
    pub tabs: Rect,
    pub queue_button: Rect,
    pub lyrics_refresh: Rect,
    pub lyrics_compare: Rect,
    pub lyrics_edit: Rect,
    pub tab_rects: [Rect; 3],
    pub panel: Rect,
    pub lyrics: Rect,
    pub queue_list: Rect,
    pub empty_back: Rect,
}

fn centered_rect(center_x: f32, center_y: f32, size: f32) -> Rect {
    Rect {
        x: center_x - size * 0.5,
        y: center_y - size * 0.5,
        w: size,
        h: size,
    }
}

pub fn geometry(layout: ShellLayout) -> NowGeometry {
    let width = layout.width;
    let height = layout.height;
    let body_top = layout.titlebar.h.max(46.0) + 4.0;
    let body_bottom = (height - 28.0).max(body_top + 200.0);
    let gutter = (width * 0.04).clamp(28.0, 72.0);
    let gap = gutter.max(32.0);
    let inset = (width * 0.025).clamp(20.0, 40.0);
    let body = Rect {
        x: gutter,
        y: body_top,
        w: (width - gutter * 2.0).max(520.0),
        h: (body_bottom - body_top).max(200.0),
    };
    let hero_width = ((body.w - gap) / 2.1).max(260.0);
    let hero = Rect {
        x: body.x,
        y: body.y,
        w: hero_width,
        h: body.h,
    };
    let pane_x = hero.right() + gap + inset + 1.0;
    let pane = Rect {
        x: pane_x,
        y: body.y,
        w: (body.right() - pane_x).max(180.0),
        h: body.h,
    };

    let cover_size = (492.0_f32)
        .min(hero.w - 28.0)
        .min(body.h - 304.0)
        .min(height * 0.47)
        .max(128.0)
        .floor();
    let rest_gain = (hero.w - 28.0 - cover_size)
        .min(cover_size * 0.18)
        .clamp(0.0, 68.0);
    let inner_width = cover_size.max(288.0).min(hero.w);
    let content_height = cover_size + 12.0 + 14.0 + META_HEIGHT + 14.0 + CONTROLS_HEIGHT;
    let cover_y = hero.y + (hero.h - content_height).max(8.0).max(0.0) * 0.5;
    let cover = Rect {
        x: hero.x + (hero.w - cover_size) * 0.5,
        y: cover_y,
        w: cover_size,
        h: cover_size,
    };
    let meta = Rect {
        x: cover.x,
        y: cover.bottom() + 26.0,
        w: cover.w,
        h: META_HEIGHT,
    };
    let title = Rect {
        x: meta.x,
        y: meta.y,
        w: (meta.w - REACTION_WIDTH - 16.0).max(80.0),
        h: 38.0,
    };
    let controls_y = meta.bottom() + 14.0;
    let controls_width = inner_width.min(360.0);
    let controls = Rect {
        x: meta.x + (meta.w - controls_width) * 0.5,
        y: controls_y,
        w: controls_width,
        h: CONTROLS_HEIGHT,
    };
    let control_center_x = controls.x + controls.w * 0.5;
    let transport_y = controls_y + PLAY_SIZE * 0.5;
    let play = centered_rect(control_center_x, transport_y, PLAY_SIZE);
    let shuffle = centered_rect(
        control_center_x - SHUFFLE_OFFSET,
        transport_y,
        TRANSPORT_BUTTON,
    );
    let previous = centered_rect(
        control_center_x - STEP_OFFSET,
        transport_y,
        TRANSPORT_BUTTON,
    );
    let next = centered_rect(
        control_center_x + STEP_OFFSET,
        transport_y,
        TRANSPORT_BUTTON,
    );
    let repeat = centered_rect(
        control_center_x + SHUFFLE_OFFSET,
        transport_y,
        TRANSPORT_BUTTON,
    );
    let seek = Rect {
        x: controls.x + 50.0,
        y: controls_y + 66.0,
        w: (controls.w - 100.0).max(80.0),
        h: 20.0,
    };
    let action_row_x = controls.x + (controls.w - ACTION_ROW_WIDTH) * 0.5;
    let action_y = controls_y + 99.0;
    let sleep_button = Rect {
        x: action_row_x,
        y: action_y,
        w: ACTION_BUTTON,
        h: ACTION_BUTTON,
    };
    let settings_button = Rect {
        x: action_row_x + ACTION_BUTTON + 6.0,
        y: action_y,
        w: ACTION_BUTTON,
        h: ACTION_BUTTON,
    };
    let ambient_button = Rect {
        x: settings_button.right() + 6.0,
        y: action_y,
        w: ACTION_BUTTON,
        h: ACTION_BUTTON,
    };
    let volume_group_x = ambient_button.right() + 6.0;
    let volume_icon = Rect {
        x: volume_group_x,
        y: action_y,
        w: ACTION_BUTTON,
        h: ACTION_BUTTON,
    };
    let volume_slider = Rect {
        x: volume_icon.right() + 8.0,
        y: action_y + 8.0,
        w: 84.0,
        h: 20.0,
    };

    let tabs = Rect {
        x: pane.x + 13.0,
        y: pane.y,
        w: 0.0,
        h: TAB_HEIGHT,
    };
    let mut cursor = tabs.x;
    let mut tab_rects = [Rect::EMPTY; 3];
    for (index, width) in TAB_WIDTHS.into_iter().enumerate() {
        tab_rects[index] = Rect {
            x: cursor,
            y: tabs.y,
            w: width,
            h: TAB_HEIGHT,
        };
        cursor += width + TAB_GAP;
    }
    let tabs = Rect {
        w: (cursor - TAB_GAP - tabs.x).max(0.0),
        ..tabs
    };
    let queue_button = Rect {
        x: pane.right() - 15.0 - 30.0,
        y: pane.y + (TAB_HEIGHT - 30.0) * 0.5,
        w: 30.0,
        h: 30.0,
    };
    let lyrics_compare = Rect {
        x: pane.right() - 15.0 - 54.0 - 6.0 - 76.0,
        y: pane.y + (TAB_HEIGHT - 28.0) * 0.5,
        w: 76.0,
        h: 28.0,
    };
    let lyrics_refresh = Rect {
        x: lyrics_compare.x - 6.0 - 74.0,
        y: lyrics_compare.y,
        w: 74.0,
        h: 28.0,
    };
    let lyrics_edit = Rect {
        x: pane.right() - 15.0 - 54.0,
        y: lyrics_compare.y,
        w: 54.0,
        h: 28.0,
    };
    let panel = Rect {
        x: pane.x,
        y: tabs.bottom(),
        w: pane.w,
        h: (pane.bottom() - tabs.bottom()).max(0.0),
    };
    let lyrics = Rect {
        x: pane.x,
        y: panel.y + LYRICS_TOP_OFFSET,
        w: pane.w,
        h: (panel.h - LYRICS_TOP_OFFSET).max(60.0),
    };
    let queue_list = Rect {
        x: pane.x,
        y: panel.y + 12.0,
        w: pane.w.max(80.0),
        h: (panel.h - 12.0).max(60.0),
    };
    let empty_back = Rect {
        x: width * 0.5 - 66.0,
        y: height * 0.5 + 34.0,
        w: 132.0,
        h: 40.0,
    };

    NowGeometry {
        body,
        hero,
        pane,
        cover,
        rest_gain,
        meta,
        title,
        shuffle,
        previous,
        play,
        next,
        repeat,
        seek,
        settings_button,
        volume_slider,
        volume_icon,
        controls,
        sleep_button,
        ambient_button,
        tabs,
        queue_button,
        lyrics_refresh,
        lyrics_compare,
        lyrics_edit,
        tab_rects,
        panel,
        lyrics,
        queue_list,
        empty_back,
    }
}

fn quiet_cover(geometry: &NowGeometry, quiet: f32) -> Rect {
    let quiet = quiet.clamp(0.0, 1.0);
    let gain = geometry.rest_gain * quiet;
    Rect {
        x: geometry.cover.x - gain * 0.5,
        y: geometry.cover.y + quiet * 3.0,
        w: geometry.cover.w + gain,
        h: geometry.cover.h + gain,
    }
}

fn quiet_meta(geometry: &NowGeometry, quiet: f32) -> Rect {
    Rect {
        y: geometry.meta.y + quiet.clamp(0.0, 1.0) * (geometry.rest_gain + 3.0),
        ..geometry.meta
    }
}

fn control_opacity(quiet: f32) -> f32 {
    (1.0 - 1.75 * quiet.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

fn lyrics_has_synced(result: &LyricsResult) -> bool {
    result.is_synced && !result.lines.is_empty()
}

fn lyrics_has_content(result: &LyricsResult) -> bool {
    !result.text.trim().is_empty() || lyrics_has_synced(result)
}

fn lyrics_preserved_result<'a>(model: &ViewModel<'a>) -> Option<&'a LyricsResult> {
    match model.lyrics_resolution {
        Some(
            LyricsResolution::Restricted {
                preserved: Some(result),
                ..
            }
            | LyricsResolution::Failed {
                preserved: Some(result),
                ..
            },
        ) if lyrics_has_content(result) => Some(result),
        _ => None,
    }
}

fn lyrics_retry_rect(model: &ViewModel<'_>, area: Rect) -> Option<Rect> {
    let retryable = matches!(
        model.lyrics_resolution,
        Some(
            LyricsResolution::Empty { .. }
                | LyricsResolution::Restricted { .. }
                | LyricsResolution::Failed { .. }
        )
    );
    if !retryable {
        return None;
    }
    if lyrics_preserved_result(model).is_some() {
        Some(Rect {
            x: area.right() - 16.0 - 104.0,
            y: area.bottom() - 36.0,
            w: 104.0,
            h: 28.0,
        })
    } else {
        let (_, _, online) = lyrics_unavailable_action_rects(area);
        Some(Rect {
            x: area.x + (area.w - 136.0) * 0.5,
            y: online.bottom() + 12.0,
            w: 136.0,
            h: 34.0,
        })
    }
}

struct LyricsEditorGeometry {
    panel: Rect,
    title: Rect,
    subtitle: Rect,
    notice: Rect,
    text_area: Rect,
    align: Rect,
    export: Rect,
    save: Rect,
    restore: Rect,
    cancel: Rect,
}

fn lyrics_editor_geometry(geometry: &NowGeometry) -> LyricsEditorGeometry {
    let body = geometry.body;
    let panel = Rect {
        x: body.x + 12.0,
        y: body.y + 6.0,
        w: (body.w - 24.0).max(320.0),
        h: (body.h - 12.0).max(220.0),
    };
    let button_y = panel.bottom() - 46.0;
    let cancel = Rect {
        x: panel.right() - 18.0 - 112.0,
        y: button_y,
        w: 112.0,
        h: 32.0,
    };
    let restore = Rect {
        x: cancel.x - 8.0 - 96.0,
        y: button_y,
        w: 96.0,
        h: 32.0,
    };
    let save = Rect {
        x: restore.x - 8.0 - 128.0,
        y: button_y,
        w: 128.0,
        h: 32.0,
    };
    let align = Rect {
        x: panel.x + 18.0,
        y: button_y,
        w: 136.0,
        h: 32.0,
    };
    let export_x = align.right() + 8.0;
    let export = Rect {
        x: export_x,
        y: button_y,
        w: 128.0_f32.min((save.x - 8.0 - export_x).max(0.0)),
        h: 32.0,
    };
    let notice_x = (panel.x + 300.0)
        .min(panel.right() - 18.0 - 80.0)
        .max(panel.x + 18.0);
    let notice = Rect {
        x: notice_x,
        y: panel.y + 14.0,
        w: (panel.right() - 18.0 - notice_x).max(0.0),
        h: 28.0,
    };
    let title = Rect {
        x: panel.x + 18.0,
        y: panel.y + 14.0,
        w: (notice.x - 12.0 - (panel.x + 18.0)).max(120.0),
        h: 28.0,
    };
    let subtitle = Rect {
        x: panel.x + 18.0,
        y: panel.y + 45.0,
        w: (panel.w - 36.0).max(120.0),
        h: 20.0,
    };
    let text_area = Rect {
        x: panel.x + 18.0,
        y: panel.y + 82.0,
        w: (panel.w - 36.0).max(120.0),
        h: (save.y - 16.0 - (panel.y + 82.0)).max(80.0),
    };
    LyricsEditorGeometry {
        panel,
        title,
        subtitle,
        notice,
        text_area,
        align,
        export,
        save,
        restore,
        cancel,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LyricsEditorMode {
    Edit,
    RestoreConfirm,
    DiscardConfirm,
}

fn lyrics_editor_mode(model: &ViewModel<'_>) -> LyricsEditorMode {
    if model.ui.lyrics_restore_confirm.is_some() {
        LyricsEditorMode::RestoreConfirm
    } else if model.ui.lyrics_editor_discard_confirm {
        LyricsEditorMode::DiscardConfirm
    } else {
        LyricsEditorMode::Edit
    }
}

fn lyrics_editor_subtitle(mode: LyricsEditorMode) -> &'static str {
    match mode {
        LyricsEditorMode::RestoreConfirm => {
            "El .lrc junto al audio difiere de ambas versiones. Confirma antes de reemplazarlo."
        }
        LyricsEditorMode::DiscardConfirm => {
            "Hay cambios sin guardar. Confirma si quieres descartar el borrador y cerrar."
        }
        LyricsEditorMode::Edit => "Formato LRC: [mm:ss.xx]texto. Ctrl+Enter guarda · Esc cancela.",
    }
}

fn lyrics_track_path_is_remote(path: &str) -> bool {
    let path = path.trim();
    path.split_once("://").is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("plugin")
            || scheme.eq_ignore_ascii_case("http")
            || scheme.eq_ignore_ascii_case("https")
    })
}

fn lyrics_editor_export_enabled(model: &ViewModel<'_>) -> bool {
    if let Some((track_id, path)) = model.ui.lyrics_editor_track.as_ref() {
        return *track_id > 0 && !lyrics_track_path_is_remote(path);
    }
    if let Some(track_id) = model.player.track_id {
        if track_id <= 0 {
            return false;
        }
        if let Some(row) = model
            .library
            .tracks
            .iter()
            .find(|row| row.track.id == track_id)
        {
            return !lyrics_track_path_is_remote(&row.track.path);
        }
        if let Some(item) = model.queue.get(model.player.queue_index) {
            return item.track_id > 0 && !lyrics_track_path_is_remote(&item.path);
        }
        return true;
    }
    false
}

fn lyrics_editor_notice_text(model: &ViewModel<'_>, max_width: f32) -> Option<String> {
    let notice = model.ui.lyrics_editor_export_notice.as_deref()?.trim();
    if notice.is_empty() {
        return None;
    }
    Some(fit_text(notice, 12.0, max_width))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LyricsEditorButton {
    rect: Rect,
    label: &'static str,
    control: ControlId,
    enabled: bool,
}

fn lyrics_editor_buttons(
    model: &ViewModel<'_>,
    editor: &LyricsEditorGeometry,
) -> Vec<LyricsEditorButton> {
    match lyrics_editor_mode(model) {
        LyricsEditorMode::RestoreConfirm => vec![
            LyricsEditorButton {
                rect: editor.save,
                label: "Sobrescribir .lrc",
                control: ControlId::LyricsRestoreConfirm,
                enabled: true,
            },
            LyricsEditorButton {
                rect: editor.cancel,
                label: "Conservar .lrc",
                control: ControlId::LyricsRestoreCancel,
                enabled: true,
            },
        ],
        LyricsEditorMode::DiscardConfirm => vec![
            LyricsEditorButton {
                rect: editor.save,
                label: "Descartar y cerrar",
                control: ControlId::LyricsEditorSave,
                enabled: true,
            },
            LyricsEditorButton {
                rect: editor.cancel,
                label: "Seguir editando",
                control: ControlId::LyricsEditorCancel,
                enabled: true,
            },
        ],
        LyricsEditorMode::Edit => {
            let alignment_active = model.ui.lyrics_alignment_active;
            vec![
                LyricsEditorButton {
                    rect: editor.align,
                    label: if alignment_active {
                        "Cancelar alineado"
                    } else {
                        "Alinear local"
                    },
                    control: if alignment_active {
                        ControlId::LyricsAlignCancel
                    } else {
                        ControlId::LyricsAlign
                    },
                    enabled: true,
                },
                LyricsEditorButton {
                    rect: editor.export,
                    label: "Exportar copia",
                    control: ControlId::LyricsEditorExport,
                    enabled: lyrics_editor_export_enabled(model),
                },
                LyricsEditorButton {
                    rect: editor.save,
                    label: "Guardar",
                    control: ControlId::LyricsEditorSave,
                    enabled: true,
                },
                LyricsEditorButton {
                    rect: editor.restore,
                    label: "Restaurar",
                    control: ControlId::LyricsRestore,
                    enabled: model.ui.lyrics_editor_restore_available,
                },
                LyricsEditorButton {
                    rect: editor.cancel,
                    label: "Cancelar",
                    control: ControlId::LyricsEditorCancel,
                    enabled: true,
                },
            ]
        }
    }
}

const EDITOR_LINE_HEIGHT: f32 = 21.0;
const EDITOR_FONT_SIZE: f32 = 13.5;
const RESTORE_CONFIRM_LINES: [&str; 4] = [
    "Se restaurará la versión anterior en la biblioteca de Ciacco.",
    "",
    "El archivo .lrc externo se conservará intacto salvo que confirmes expresamente su reemplazo.",
    "Cancelar no modifica la base de datos ni ningún archivo.",
];
const DISCARD_CONFIRM_LINES: [&str; 4] = [
    "Hay cambios sin guardar en esta letra.",
    "",
    "Si descartas, se cerrará el editor y se perderá el borrador actual.",
    "Seguir editando conserva el texto; no se guarda ni se modifica ningún archivo.",
];

pub fn lyrics_editor_viewport_rows(layout: ShellLayout) -> usize {
    let geometry = geometry(layout);
    let editor = lyrics_editor_geometry(&geometry);
    (((editor.text_area.h - 18.0) / EDITOR_LINE_HEIGHT)
        .floor()
        .max(1.0)) as usize
}

fn wrap_editor_line<'a>(text: &'a str, max_width: f32) -> Vec<(std::ops::Range<usize>, &'a str)> {
    let max_width = max_width.max(EDITOR_FONT_SIZE * 2.0);
    if text.is_empty() {
        return vec![(0..0, "")];
    }
    let mut rows = Vec::new();
    let mut start = 0usize;
    while start < text.len() {
        let mut width = 0.0f32;
        let mut end = start;
        let mut break_at = None;
        for (offset, cluster) in lyric_clusters(&text[start..]) {
            let advance = editor_cluster_width(cluster);
            if end > start && width + advance > max_width {
                break;
            }
            width += advance;
            end = start + offset + cluster.len();
            if !is_visible_lyric_cluster(cluster) {
                break_at = Some(end);
            }
        }
        if end < text.len() {
            if let Some(point) = break_at {
                if point > start {
                    end = point;
                }
            }
        }
        if end <= start {
            end = start
                + lyric_clusters(&text[start..])
                    .next()
                    .map_or(0, |(_, cluster)| cluster.len());
        }
        rows.push((start..end, &text[start..end]));
        start = end;
    }
    rows
}

fn editor_cluster_width(cluster: &str) -> f32 {
    lyric_text_width(cluster, EDITOR_FONT_SIZE, 0.0)
}

fn lyrics_editor_rows<'a>(
    draft: &'a str,
    scroll_line: usize,
    text_width: f32,
    max_rows: usize,
) -> Vec<(usize, usize, std::ops::Range<usize>, &'a str)> {
    let line_count = draft.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let first_line = scroll_line.min(line_count.saturating_sub(1));
    let mut rows = Vec::new();
    let mut line_start = 0usize;
    for (line_index, line_text) in draft.split('\n').enumerate() {
        if line_index >= first_line {
            for (range, row_text) in wrap_editor_line(line_text, text_width) {
                rows.push((line_start, line_text.len(), range, row_text));
                if rows.len() >= max_rows {
                    break;
                }
            }
            if rows.len() >= max_rows {
                break;
            }
        }
        line_start += line_text.len() + 1;
    }
    rows
}

pub fn lyrics_editor_cursor_at(
    layout: ShellLayout,
    draft: &str,
    scroll_line: usize,
    x: f32,
    y: f32,
) -> Option<usize> {
    let geometry = geometry(layout);
    let editor = lyrics_editor_geometry(&geometry);
    if !editor.text_area.contains(x, y) {
        return None;
    }
    let text_width = (editor.text_area.w - 24.0).max(80.0);
    let max_rows = (((editor.text_area.h - 18.0) / EDITOR_LINE_HEIGHT)
        .floor()
        .max(1.0)) as usize;
    let rows = lyrics_editor_rows(draft, scroll_line, text_width, max_rows);
    let Some((last_start, _, last_range, _)) = rows.last() else {
        return Some(draft.len());
    };
    let relative_y = y - (editor.text_area.y + 8.0);
    let row_index = if relative_y <= 0.0 {
        0
    } else {
        (relative_y / EDITOR_LINE_HEIGHT).floor() as usize
    };
    if row_index >= rows.len() {
        return Some(
            (*last_start)
                .saturating_add(last_range.end)
                .min(draft.len()),
        );
    }
    let (line_start, _, range, row_text) = rows.get(row_index)?;
    let line_start = *line_start;
    let row_text = *row_text;
    let global_start = line_start.saturating_add(range.start).min(draft.len());
    let global_end = line_start
        .saturating_add(range.end)
        .clamp(global_start, draft.len());
    let row_x = editor.text_area.x + 12.0;
    if x <= row_x {
        return Some(global_start);
    }
    let local_x = x - row_x;
    let mut width = 0.0f32;
    for (offset, cluster) in lyric_clusters(row_text) {
        let advance = editor_cluster_width(cluster);
        if local_x < width + advance * 0.5 {
            return Some(
                global_start
                    .saturating_add(offset)
                    .clamp(global_start, global_end),
            );
        }
        width += advance;
    }
    Some(global_end)
}

pub fn lyrics_editor_text_contains(layout: ShellLayout, x: f32, y: f32) -> bool {
    let geometry = geometry(layout);
    lyrics_editor_geometry(&geometry).text_area.contains(x, y)
}

fn comparison_candidate_rects(area: Rect, count: usize) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let available_height = (area.h - 86.0).max(58.0);
    let visible = count.min((available_height / 58.0).floor().max(1.0) as usize);
    let width = (area.w - LYRICS_INSET * 2.0).max(120.0);
    (0..visible)
        .map(|index| Rect {
            x: area.x + LYRICS_INSET,
            y: area.y + 62.0 + index as f32 * 58.0,
            w: width,
            h: 50.0,
        })
        .collect()
}

fn lyric_line_height(font_size: f32) -> f32 {
    font_size * LYRICS_LINE_FACTOR
}

fn display_title<'a>(model: &'a ViewModel<'_>) -> &'a str {
    let title = model.player.title.trim();
    if title.is_empty() {
        "Sin título"
    } else {
        title
    }
}

fn estimated_text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|ch| lyric_char_width(ch, size) * 0.95)
        .sum()
}

fn fit_text(text: &str, size: f32, max_width: f32) -> String {
    if max_width <= 0.0 || estimated_text_width(text, size) <= max_width {
        return text.to_owned();
    }
    let ellipsis = '…';
    let mut remaining = max_width - lyric_char_width(ellipsis, size) * 0.95;
    let mut fitted = String::new();
    for ch in text.chars() {
        let advance = lyric_char_width(ch, size) * 0.95;
        if advance > remaining {
            break;
        }
        fitted.push(ch);
        remaining -= advance;
    }
    while fitted.ends_with(' ') {
        fitted.pop();
    }
    fitted.push(ellipsis);
    fitted
}

/// Segoe UI Variable advance estimate for the title line. Drawing replaces it
/// with DirectWrite's measured advance; hit testing uses this tighter estimate
/// so the reaction capsule is reachable without a renderer reference.
fn estimated_title_width(text: &str) -> f32 {
    let width: f32 = text
        .chars()
        .map(|ch| match ch {
            ' ' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' => 0.28,
            'i' | 'l' | 'I' | 'j' => 0.24,
            'f' | 't' | 'r' => 0.35,
            'm' | 'w' | 'M' | 'W' => 0.84,
            '0'..='9' => 0.57,
            'A'..='Z' => 0.64,
            _ => 0.52,
        })
        .sum();
    (width * 29.0 - text.chars().count() as f32 * 0.12).max(0.0)
}

/// Qt lays the local reaction capsule out after the measured title advance:
/// 36 dp heart + 36 dp exclusion + 8 dp gutter inside one 80 × 40 glass pill.
fn reaction_geometry(meta: Rect, title_width: f32) -> (Rect, Rect, Rect) {
    let width = REACTION_WIDTH.min(meta.w).max(0.0);
    let x = (meta.x + title_width.ceil() + 14.0)
        .min((meta.right() - width).max(meta.x))
        .max(meta.x);
    let capsule = Rect {
        x,
        y: meta.y,
        w: width,
        h: REACTION_HEIGHT,
    };
    let button_y = capsule.y + (capsule.h - REACTION_BUTTON) * 0.5;
    let heart = Rect {
        x: capsule.x + REACTION_INSET,
        y: button_y,
        w: REACTION_BUTTON,
        h: REACTION_BUTTON,
    };
    let dislike = Rect {
        x: capsule.right() - REACTION_INSET - REACTION_BUTTON,
        y: button_y,
        w: REACTION_BUTTON,
        h: REACTION_BUTTON,
    };
    (capsule, heart, dislike)
}

fn rgb_hue_saturation(color: Color) -> Option<(f32, f32, f32)> {
    let max = color.r.max(color.g).max(color.b);
    let min = color.r.min(color.g).min(color.b);
    let delta = max - min;
    if !delta.is_finite() || delta < 0.025 {
        return None;
    }
    let lightness = (max + min) * 0.5;
    let denominator = 1.0 - (2.0 * lightness - 1.0).abs();
    if denominator <= 0.001 {
        return None;
    }
    let saturation = (delta / denominator).clamp(0.0, 1.0);
    let sector = if (max - color.r).abs() < f32::EPSILON {
        ((color.g - color.b) / delta).rem_euclid(6.0)
    } else if (max - color.g).abs() < f32::EPSILON {
        (color.b - color.r) / delta + 2.0
    } else {
        (color.r - color.g) / delta + 4.0
    };
    Some(((sector / 6.0).rem_euclid(1.0), saturation, lightness))
}

fn backdrop_field_colors(theme: &crate::theme::Theme) -> Option<(Color, Color)> {
    let (hue, saturation, lightness) = rgb_hue_saturation(theme.accent)?;
    if theme.dark {
        Some((
            hsl_color(
                (hue + 0.0038).rem_euclid(1.0),
                (saturation * 1.924).clamp(0.58, 0.92),
                (lightness * 0.70 + 0.0225).clamp(0.22, 0.38),
            ),
            hsl_color(
                (hue + 0.0053).rem_euclid(1.0),
                (saturation * 1.779).clamp(0.52, 0.90),
                (lightness + 0.0215).clamp(0.24, 0.46),
            ),
        ))
    } else {
        Some((
            hsl_color(
                (hue - 0.023).rem_euclid(1.0),
                (saturation * 1.967).clamp(0.62, 0.94),
                (lightness * 0.70 + 0.075).clamp(0.24, 0.42),
            ),
            hsl_color(
                (hue - 0.028).rem_euclid(1.0),
                (saturation * 1.595).clamp(0.42, 0.76),
                (lightness + 0.0135).clamp(0.24, 0.42),
            ),
        ))
    }
}

fn backdrop_bloom_color(theme: &crate::theme::Theme) -> Option<Color> {
    let (hue, saturation, _) = rgb_hue_saturation(theme.accent)?;
    if theme.dark {
        Some(hsl_color(
            (hue - 0.021).rem_euclid(1.0),
            (saturation * 1.585).clamp(0.52, 0.82),
            0.451,
        ))
    } else {
        Some(hsl_color(
            (hue + 0.0177).rem_euclid(1.0),
            (saturation * 1.14).clamp(0.36, 0.68),
            0.504,
        ))
    }
}

fn secondary_ink(theme: &crate::theme::Theme) -> Color {
    if theme.dark {
        Color::WHITE.with_alpha(0.72)
    } else {
        theme.text_secondary
    }
}

fn detail_ink(theme: &crate::theme::Theme) -> Color {
    if theme.dark {
        Color::WHITE.with_alpha(0.58)
    } else {
        theme.text_secondary
    }
}

fn queue_remaining(model: &ViewModel<'_>) -> usize {
    model
        .queue
        .len()
        .saturating_sub(model.player.queue_index.saturating_add(1))
}

const NP_QUEUE_ACTION_SIZE: f32 = 24.0;
const NP_QUEUE_ACTION_GAP: f32 = 2.0;

fn np_queue_action_rects(row: Rect) -> (Rect, Rect, Rect) {
    let remove = Rect {
        x: row.right() - 4.0 - NP_QUEUE_ACTION_SIZE,
        y: row.y + (row.h - NP_QUEUE_ACTION_SIZE) * 0.5,
        w: NP_QUEUE_ACTION_SIZE,
        h: NP_QUEUE_ACTION_SIZE,
    };
    let down = Rect {
        x: remove.x - NP_QUEUE_ACTION_GAP - NP_QUEUE_ACTION_SIZE,
        ..remove
    };
    let up = Rect {
        x: down.x - NP_QUEUE_ACTION_GAP - NP_QUEUE_ACTION_SIZE,
        ..down
    };
    (up, down, remove)
}

fn draw_np_queue_action(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    control: ControlId,
    enabled: bool,
) {
    let theme = model.theme;
    let hovered = enabled && model.hover == Some(control);
    if hovered {
        renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, 6.0, theme.hover);
    }
    let color = if !enabled {
        theme.muted.with_alpha(0.3)
    } else if hovered {
        theme.text
    } else {
        theme.text_secondary
    };
    match control {
        ControlId::QueueRemove(_) => {
            icon_stroked(renderer, icons::DELETE, rect.inset(5.5), 1.6, color);
        }
        ControlId::QueueMoveUp(_) => text_centered(
            renderer,
            "↑",
            rect,
            13.5,
            Weight::SemiBold,
            Align::Center,
            color,
        ),
        ControlId::QueueMoveDown(_) => text_centered(
            renderer,
            "↓",
            rect,
            13.5,
            Weight::SemiBold,
            Align::Center,
            color,
        ),
        _ => {}
    }
}

pub fn queue_scroll_max(model: &ViewModel<'_>) -> f32 {
    let geometry = geometry(model.layout);
    let remaining = queue_remaining(model);
    let content_height = if remaining == 0 {
        0.0
    } else {
        remaining as f32 * QUEUE_ROW_PITCH - QUEUE_ROW_SPACING
    };
    let list_height = (content_height - geometry.queue_list.h).max(0.0);
    if model.layout.now_playing && model.now_tab == 1 {
        list_height
    } else {
        0.0
    }
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    let geometry = geometry(model.layout);
    let quiet = model.now_quiet.clamp(0.0, 1.0);
    let cover = quiet_cover(&geometry, quiet);
    let meta = quiet_meta(&geometry, quiet);
    let controls_live = control_opacity(quiet) > 0.18;
    if model.player.track_id.is_none() {
        return geometry
            .empty_back
            .contains(x, y)
            .then_some(ControlId::NowBack);
    }
    if model.ui.lyrics_editor_open {
        let editor = lyrics_editor_geometry(&geometry);
        return lyrics_editor_buttons(model, &editor)
            .into_iter()
            .find(|button| button.enabled && button.rect.contains(x, y))
            .map(|button| button.control);
    }
    for (index, rect) in geometry.tab_rects.into_iter().enumerate() {
        if rect.contains(x, y) {
            return Some(ControlId::NowTab(index));
        }
    }
    if model.now_tab == 1 && geometry.queue_button.contains(x, y) {
        return Some(ControlId::NowQueue);
    }
    if model.now_tab == 0 {
        if let Some(retry) = lyrics_retry_rect(model, geometry.lyrics) {
            if retry.contains(x, y) {
                return Some(ControlId::LyricsRetry);
            }
        }
        if lyrics_review_available(model) {
            if model.ui.lyrics_review_open {
                let controls = [
                    ControlId::LyricsGenerate,
                    ControlId::LyricsOnlineSearch,
                    ControlId::LyricsCompare,
                ];
                for (index, rect) in lyrics_review_menu_rects(&geometry).into_iter().enumerate() {
                    if rect.contains(x, y) {
                        return Some(controls[index]);
                    }
                }
            }
            if lyrics_review_rect(&geometry).contains(x, y) {
                return Some(ControlId::LyricsReviewMenu);
            }
            if model.ui.lyrics_review_open && geometry.lyrics.contains(x, y) {
                return Some(ControlId::LyricsReviewMenu);
            }
            let (generate, models, online) = lyrics_unavailable_action_rects(geometry.lyrics);
            if generate.contains(x, y) {
                return Some(ControlId::LyricsGenerate);
            }
            if models.contains(x, y) {
                return Some(ControlId::LyricsModels);
            }
            if online.contains(x, y) {
                return Some(ControlId::LyricsOnlineSearch);
            }
        } else {
            if geometry.lyrics_compare.contains(x, y) {
                return Some(ControlId::LyricsCompare);
            }
            if geometry.lyrics_refresh.contains(x, y) {
                return Some(ControlId::LyricsRefresh);
            }
            if geometry.lyrics_edit.contains(x, y) {
                return Some(ControlId::LyricsEdit);
            }
        }
        if let Some(LyricsResolution::Comparison { candidates, .. }) = model.lyrics_resolution {
            for (index, rect) in comparison_candidate_rects(geometry.lyrics, candidates.len())
                .into_iter()
                .enumerate()
            {
                if rect.contains(x, y) {
                    return Some(ControlId::LyricsVersion(index));
                }
            }
        }
    }
    if model.player.track_id.is_some() {
        let (_, heart, dislike) =
            reaction_geometry(meta, estimated_title_width(display_title(model)));
        if heart.contains(x, y) {
            return Some(ControlId::NowHeart);
        }
        if dislike.contains(x, y) {
            return Some(ControlId::NowDislike);
        }
    }
    if cover.contains(x, y) {
        return Some(ControlId::NowPlayPause);
    }
    if controls_live {
        if geometry.settings_button.contains(x, y) {
            return Some(ControlId::DockEqualizer);
        }
        if geometry.sleep_button.contains(x, y) {
            return Some(ControlId::DockSleep);
        }
        if geometry.ambient_button.contains(x, y) {
            return Some(ControlId::DockAmbient);
        }
        for (rect, control) in [
            (geometry.play, ControlId::NowPlayPause),
            (geometry.shuffle, ControlId::NowShuffle),
            (geometry.previous, ControlId::NowPrevious),
            (geometry.next, ControlId::NowNext),
            (geometry.repeat, ControlId::NowRepeat),
            (geometry.seek, ControlId::NowSeek),
            (geometry.volume_slider, ControlId::NowVolume),
            (geometry.volume_icon, ControlId::NowMute),
        ] {
            if rect.contains(x, y) {
                return Some(control);
            }
        }
    }
    if model.now_tab == 1 {
        let list = geometry.queue_list;
        if list.contains(x, y) {
            let local_y = y - list.y + model.scroll.queue;
            let visible_index = (local_y / QUEUE_ROW_PITCH).floor().max(0.0) as usize;
            let row_offset = local_y - visible_index as f32 * QUEUE_ROW_PITCH;
            let queue_index = model.player.queue_index.saturating_add(1 + visible_index);
            if queue_index < model.queue.len() && row_offset < QUEUE_ROW_HEIGHT {
                let row = Rect {
                    x: list.x,
                    y: list.y + visible_index as f32 * QUEUE_ROW_PITCH - model.scroll.queue,
                    w: list.w,
                    h: QUEUE_ROW_HEIGHT,
                };
                let (up, down, remove) = np_queue_action_rects(row);
                if up.contains(x, y) {
                    return (queue_index > 0).then_some(ControlId::QueueMoveUp(queue_index));
                }
                if down.contains(x, y) {
                    return (queue_index + 1 < model.queue.len())
                        .then_some(ControlId::QueueMoveDown(queue_index));
                }
                if remove.contains(x, y) {
                    return Some(ControlId::QueueRemove(queue_index));
                }
                return Some(ControlId::QueueRow(queue_index));
            }
        }
    }
    None
}

fn draw_backdrop(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let layout = model.layout;
    let theme = model.theme;
    let width = layout.width;
    let height = layout.height;
    renderer.draw_gradient_v(0.0, 0.0, width, height, 0.0, theme.bg, theme.bg);

    let has_color = model.player.track_id.is_some() && rgb_hue_saturation(theme.accent).is_some();
    let wash_a = if has_color {
        theme.accent
    } else {
        theme.ambient
    };
    let wash_b = theme.accent;
    let alpha_a = if has_color {
        if theme.dark {
            0.689
        } else {
            0.652
        }
    } else if theme.dark {
        0.24
    } else {
        0.35
    };
    let alpha_b = if has_color {
        if theme.dark {
            0.341
        } else {
            0.669
        }
    } else if theme.dark {
        0.12
    } else {
        0.10
    };
    renderer.draw_radial_glow(
        0.0,
        0.0,
        width,
        height,
        width * 0.20,
        height * 0.20,
        width * 0.75,
        height * 0.90,
        wash_a.with_alpha(alpha_a),
        wash_a.with_alpha(0.0),
    );
    renderer.draw_radial_glow(
        0.0,
        0.0,
        width,
        height,
        width * 0.86,
        height * 0.78,
        width * 0.64,
        height * 0.80,
        wash_b.with_alpha(alpha_b),
        wash_b.with_alpha(0.0),
    );
    if !theme.dark {
        let white = Color::WHITE;
        renderer.draw_radial_glow(
            0.0,
            0.0,
            width,
            height,
            width * 0.52,
            height * 0.42,
            width * 0.50,
            height * 0.50,
            white.with_alpha(if has_color { 0.366 } else { 0.70 }),
            white.with_alpha(0.0),
        );
    }
    if has_color {
        if let Some((top, bottom)) = backdrop_field_colors(theme) {
            let opacity = if theme.dark { 0.739 } else { 0.610 };
            renderer.draw_gradient_v(
                0.0,
                0.0,
                width,
                height,
                0.0,
                top.with_alpha(opacity),
                bottom.with_alpha(opacity),
            );
        }
    }

    // One four-stop brush keeps Qt's 42–62 % plateau seamless at every DPI.
    renderer.draw_gradient_v_stops(
        0.0,
        0.0,
        width,
        height,
        0.0,
        &[
            (0.0, theme.np_scrim_top),
            (0.42, theme.np_scrim_mid),
            (0.62, theme.np_scrim_mid),
            (1.0, theme.np_scrim_bot),
        ],
    );

    // Horizontal edge vignette: Qt spans 0–16 % on the left and 78–100 % on
    // the right, independently of height.
    let edge = theme.np_scrim_edge;
    let edge_clear = edge.with_alpha(0.0);
    renderer.draw_gradient_h(0.0, 0.0, width * 0.16, height, 0.0, edge, edge_clear);
    renderer.draw_gradient_h(
        width * 0.78,
        0.0,
        width * 0.22,
        height,
        0.0,
        edge_clear,
        edge,
    );
    if has_color {
        if let Some(bloom) = backdrop_bloom_color(theme) {
            let blooms: &[(f32, f32, f32, f32, f32, f32)] = if theme.dark {
                &[
                    (0.7721, 0.8087, 0.4673, 0.7821, 0.6683, 1.9973),
                    (0.1744, 1.0200, 0.2859, 0.9297, 0.1594, 0.7145),
                    (0.5177, 0.2896, 0.4387, 0.7841, 0.6187, 1.5062),
                ]
            } else {
                &[
                    (0.4105, 0.1761, 0.5190, 0.5797, 0.3213, 1.2658),
                    (0.6458, 0.7659, 0.9962, 0.7343, 0.0642, 0.6222),
                ]
            };
            for &(cx, cy, rx, ry, alpha, power) in blooms {
                renderer.draw_radial_bloom(
                    0.0,
                    0.0,
                    width,
                    height,
                    width * cx,
                    height * cy,
                    width * rx,
                    height * ry,
                    bloom.with_alpha(alpha),
                    power,
                );
            }
        }
    }
}

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let layout = model.layout;
    let geometry = geometry(layout);

    let started = std::time::Instant::now();
    let backdrop_key = backdrop_layer_key(model);
    if !renderer.draw_layer("np_backdrop", backdrop_key, 1.0) {
        draw_backdrop(renderer, model);
    }
    crate::profile::add(crate::profile::BACKDROP, started.elapsed());
    if let Some(effect) = model.effect {
        let started = std::time::Instant::now();
        renderer.draw_effect(
            effect.kind,
            effect.rect.x,
            effect.rect.y,
            effect.rect.w,
            effect.rect.h,
            1.0,
        );
        crate::profile::add(crate::profile::EFFECT_DRAW, started.elapsed());
    }

    if model.player.track_id.is_none() {
        draw_empty(renderer, model, &geometry);
        return;
    }
    let started = std::time::Instant::now();
    draw_left(renderer, model, &geometry, covers);
    crate::profile::add(crate::profile::LEFT, started.elapsed());
    let started = std::time::Instant::now();
    draw_tabs(renderer, model, &geometry);
    crate::profile::add(crate::profile::TABS, started.elapsed());
    let started = std::time::Instant::now();
    match model.now_tab {
        1 => draw_queue_tab(renderer, model, &geometry, covers),
        2 => draw_artist_tab(renderer, model, &geometry, covers),
        _ => draw_lyrics(renderer, model, &geometry),
    }
    if model.ui.lyrics_editor_open {
        draw_lyrics_editor(renderer, model, &geometry);
    }
    let tag = match model.now_tab {
        1 => crate::profile::QUEUE_TAB,
        2 => crate::profile::ARTIST_TAB,
        _ => crate::profile::LYRICS,
    };
    crate::profile::add(tag, started.elapsed());
}

fn draw_empty(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    let theme = model.theme;
    let center_x = model.layout.width * 0.5;
    let center_y = model.layout.height * 0.5 - 40.0;
    icon(
        renderer,
        icons::ALBUM,
        centered_rect(center_x, center_y - 52.0, 58.0),
        theme.muted,
    );
    text(
        renderer,
        "No se está reproduciendo nada",
        Rect {
            x: center_x - 220.0,
            y: center_y + 8.0,
            w: 440.0,
            h: 34.0,
        },
        24.0,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
    let hovered = model.hover == Some(ControlId::NowBack);
    renderer.draw_rect(
        geometry.empty_back.x,
        geometry.empty_back.y,
        geometry.empty_back.w,
        geometry.empty_back.h,
        RADIUS_MD,
        if hovered {
            theme.glass_card_hover
        } else {
            theme.glass_card
        },
    );
    text_centered(
        renderer,
        "Volver",
        geometry.empty_back,
        14.0,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
}

fn current_track_row<'a>(model: &'a ViewModel<'_>) -> Option<&'a crate::state::TrackRow> {
    let track_id = model.player.track_id?;
    model
        .library
        .tracks
        .iter()
        .find(|row| row.track.id == track_id)
}

fn quality_label(model: &ViewModel<'_>) -> String {
    let Some(row) = current_track_row(model) else {
        return if model.player.lossless {
            "Audio sin pérdida".into()
        } else {
            "Audio local".into()
        };
    };
    let codec = match row.track.mime_type.to_ascii_lowercase().as_str() {
        "audio/flac" | "audio/x-flac" => "FLAC",
        "audio/wav" | "audio/x-wav" => "WAV",
        "audio/mpeg" => "MP3",
        "audio/ogg" | "audio/opus" => "OGG",
        "audio/mp4" | "audio/x-m4a" => "M4A",
        _ if row.track.lossless => "Sin pérdida",
        _ => "Audio",
    };
    let mut parts = vec![codec.to_owned()];
    if row.track.sample_rate > 0 {
        parts.push(format!("{:.1} kHz", row.track.sample_rate as f32 / 1000.0));
    }
    if row.track.bit_rate > 0 {
        parts.push(format!("{} kbps", row.track.bit_rate));
    }
    parts.join(" · ")
}

fn draw_cover_shadow(renderer: &mut Renderer, theme: &crate::theme::Theme, cover: Rect) {
    // Qt's SoftShadow offsets the silhouette by 22 dp and blurs it with a
    // roughly 4 dp Gaussian sigma. Nested alpha shells reproduce that normal
    // CDF edge without allocating or blurring a texture every frame.
    let shadow = theme.shadow;
    let shifted_y = cover.y + 22.0;
    let sigma = 5.2_f32;
    let expansions = [
        18.0, 15.0, 13.0, 11.0, 9.0, 7.5, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0, 0.0, -1.0, -1.8, -2.8,
        -4.0, -5.5, -7.0, -9.0, -12.0, -16.0, -22.0,
    ];
    let mut outside = 0.0_f32;
    for expand in expansions {
        let coverage = 1.0 / (1.0 + (expand * 1.702 / sigma).exp());
        let desired = shadow.a * coverage;
        let alpha = ((desired - outside) / (1.0 - outside).max(0.001)).clamp(0.0, 1.0);
        outside = 1.0 - (1.0 - outside) * (1.0 - alpha);
        if alpha <= 0.0005 {
            continue;
        }
        renderer.draw_rect(
            cover.x - expand,
            shifted_y - expand,
            cover.w + expand * 2.0,
            cover.h + expand * 2.0,
            (NP_COVER_RADIUS + expand).max(0.0),
            shadow.with_alpha(alpha),
        );
    }
}

fn fade(color: Color, opacity: f32) -> Color {
    color.with_alpha(color.a * opacity.clamp(0.0, 1.0))
}

fn draw_left(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let accent = theme.accent;
    let vivid = vivid_accent(theme.accent, theme.dark);
    let quiet = model.now_quiet.clamp(0.0, 1.0);
    let cover = quiet_cover(geometry, quiet);
    let meta = quiet_meta(geometry, quiet);
    let controls_alpha = control_opacity(quiet);
    let playing = model.player.playing && !model.progress.is_paused;

    draw_cover_shadow(renderer, theme, cover);
    renderer.draw_rect(
        cover.x,
        cover.y,
        cover.w,
        cover.h,
        NP_COVER_RADIUS,
        theme.cover_bg,
    );
    let pixels = raster_pixels(cover.w, model.dpr, 1.0);
    let cover_id = model
        .current_cover_path
        .and_then(|path| covers(Some(path), pixels));
    if let Some(id) = cover_id {
        renderer.draw_rounded_texture(id, cover.x, cover.y, cover.w, cover.h, NP_COVER_RADIUS);
    } else {
        icon(
            renderer,
            icons::ALBUM,
            cover.inset(cover.w * 0.28),
            theme.muted,
        );
    }
    renderer.draw_rect(
        cover.x + 18.0,
        cover.y + 0.8,
        (cover.w - 36.0).max(0.0),
        1.0,
        0.0,
        theme.sheen_top.with_alpha(theme.sheen_top.a * 0.75),
    );
    border(renderer, cover, NP_COVER_RADIUS, theme.border);
    if !playing {
        renderer.draw_rect(
            cover.x,
            cover.y,
            cover.w,
            cover.h,
            NP_COVER_RADIUS,
            Color::BLACK.with_alpha(0.56),
        );
        let play_button = centered_rect(cover.x + cover.w * 0.5, cover.y + cover.h * 0.5, 62.0);
        renderer.draw_ellipse(
            play_button.x,
            play_button.y,
            play_button.w,
            play_button.h,
            accent,
        );
        icon(
            renderer,
            icons::PLAY,
            play_button.inset(17.0),
            readable_ink(theme.accent),
        );
    }

    let title_value = display_title(model);
    let title_size = if geometry.hero.w < 385.0 { 23.0 } else { 29.0 };
    let title_text = fit_text(title_value, title_size, geometry.title.w);
    let title_rect = Rect {
        y: meta.y,
        ..geometry.title
    };
    text_face_tracked(
        renderer,
        &title_text,
        title_rect,
        title_size,
        Weight::SemiBold,
        FontFace::Ui,
        Align::Left,
        theme.text,
        -0.36,
    );

    let loved = current_track_row(model).is_some_and(|row| row.track.love > 0);
    if model.player.track_id.is_some() {
        let measured =
            renderer.measure_text_width(&title_text, title_size, Weight::SemiBold, FontFace::Ui);
        // QML's title uses `font.letterSpacing: -0.36`; subtract the tracking
        // from the advance used by the immediately adjacent reactions Flow.
        let title_width = (measured - title_text.chars().count() as f32 * 0.36).max(0.0);
        let (capsule, heart, dislike) = reaction_geometry(meta, title_width);
        renderer.draw_rect(
            capsule.x,
            capsule.y,
            capsule.w,
            capsule.h,
            capsule.h * 0.5,
            theme.glass_inset,
        );
        border(
            renderer,
            capsule,
            capsule.h * 0.5,
            theme.glass_border_strong,
        );
        let heart_hover = model.hover == Some(ControlId::NowHeart);
        if heart_hover {
            renderer.draw_ellipse(heart.x, heart.y, heart.w, heart.h, theme.hover);
        }
        icon_stroked(
            renderer,
            if loved {
                icons::HEART_FILLED
            } else {
                icons::HEART
            },
            heart.inset(7.0),
            ICON_BUTTON_STROKE,
            if loved {
                theme.love
            } else if heart_hover {
                theme.text
            } else {
                secondary_ink(theme)
            },
        );
        let dislike_hover = model.hover == Some(ControlId::NowDislike);
        if dislike_hover {
            renderer.draw_ellipse(dislike.x, dislike.y, dislike.w, dislike.h, theme.hover);
        }
        // `ReactionButton.qml` renders its exclusion path on a 24-unit grid
        // scaled to 0.81 with a 1.8-unit stroke.
        let dislike_icon = dislike.inset((REACTION_BUTTON - 24.0 * 0.81) * 0.5);
        icon_stroked(
            renderer,
            icons::DISLIKE,
            dislike_icon,
            1.8,
            if model.current_disliked {
                theme.accent_ink
            } else {
                secondary_ink(theme)
            },
        );
    }

    // QML bars keep their bottom anchored and scale from 27 % to 100 %.
    let artist_row_y = meta.y + ARTIST_ROW_OFFSET;
    let levels = [
        model.progress.meters.level_low,
        model.progress.meters.level_mid,
        model.progress.meters.level_high,
    ];
    let eq_live = playing && theme.motion && !model.settings.lite_mode;
    for (index, level) in levels.into_iter().enumerate() {
        let scale = if eq_live {
            (0.27 + level.clamp(0.0, 1.0) * 1.46).clamp(0.27, 1.0)
        } else {
            0.27
        };
        let h = 15.0 * scale;
        renderer.draw_rect(
            meta.x + index as f32 * 5.5,
            artist_row_y + 17.0 - h,
            3.0,
            h,
            1.5,
            vivid.with_alpha(if playing { 0.88 } else { 0.62 }),
        );
    }
    let artist_value = if model.player.artist.trim().is_empty() {
        "Artista desconocido"
    } else {
        model.player.artist.as_str()
    };
    let artist_width = (meta.w - 25.0).max(40.0);
    let artist_text = fit_text(artist_value, 15.0, artist_width);
    text(
        renderer,
        &artist_text,
        Rect {
            x: meta.x + 25.0,
            y: artist_row_y,
            w: artist_width,
            h: 20.0,
        },
        15.0,
        Weight::Normal,
        Align::Left,
        theme.text.with_alpha(0.82),
    );

    let album_value = if model.player.album.trim().is_empty() {
        "Álbum desconocido".to_owned()
    } else {
        model.player.album.clone()
    };
    let year_value = current_track_row(model)
        .map(|row| row.track.year)
        .filter(|year| *year > 0)
        .map(|year| year.to_string())
        .unwrap_or_default();
    let quality = quality_label(model);
    let secondary = secondary_ink(theme);
    let detail = detail_ink(theme);
    let mut row_x = meta.x;
    let row_y = meta.y + ALBUM_ROW_OFFSET;
    for (part, color) in [
        (album_value.as_str(), secondary),
        (year_value.as_str(), secondary),
        (quality.as_str(), detail),
    ] {
        if part.is_empty() {
            continue;
        }
        let remaining = meta.right() - row_x;
        if remaining < 12.0 {
            break;
        }
        let label = fit_text(part, 13.0, remaining);
        let width = estimated_text_width(&label, 13.0);
        text(
            renderer,
            &label,
            Rect {
                x: row_x,
                y: row_y,
                w: remaining,
                h: 18.0,
            },
            13.0,
            Weight::Normal,
            Align::Left,
            color,
        );
        row_x += width + 14.0;
    }

    if controls_alpha > 0.005 {
        draw_transport(renderer, model, geometry, accent, controls_alpha);
        draw_seek(renderer, model, geometry, accent, controls_alpha);
        draw_volume(renderer, model, geometry, accent, controls_alpha);
    }
}

fn draw_transport(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    accent: Color,
    opacity: f32,
) {
    let theme = model.theme;
    let items = [
        (
            geometry.shuffle,
            ControlId::NowShuffle,
            icons::SHUFFLE,
            model.player.shuffle,
            10.5,
        ),
        (
            geometry.previous,
            ControlId::NowPrevious,
            icons::PREVIOUS,
            false,
            7.0,
        ),
        (geometry.next, ControlId::NowNext, icons::NEXT, false, 7.0),
        (
            geometry.repeat,
            ControlId::NowRepeat,
            if model.player.loop_mode == LoopMode::One {
                icons::REPEAT_ONE
            } else {
                icons::REPEAT
            },
            model.player.loop_mode != LoopMode::Off,
            10.5,
        ),
    ];
    for (rect, control, glyph, active, inset) in items {
        let hovered = model.hover == Some(control);
        if hovered {
            renderer.draw_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                RADIUS_SM,
                fade(theme.hover, opacity),
            );
        }
        icon_stroked(
            renderer,
            glyph,
            rect.inset(inset),
            ICON_BUTTON_STROKE,
            fade(
                if active {
                    theme.accent_ink
                } else if hovered {
                    theme.text
                } else {
                    theme.text_secondary
                },
                opacity,
            ),
        );
    }
    let play = geometry.play;
    let hovered = model.hover == Some(ControlId::NowPlayPause);
    renderer.draw_ellipse(
        play.x,
        play.y,
        play.w,
        play.h,
        fade(
            if hovered {
                accent.lerp(Color::WHITE, 0.06)
            } else {
                accent
            },
            opacity,
        ),
    );
    icon_stroked(
        renderer,
        if model.player.playing && !model.progress.is_paused {
            icons::PAUSE
        } else {
            icons::PLAY
        },
        play.inset(16.0),
        ICON_BUTTON_STROKE,
        fade(theme.accent_text, opacity),
    );
}

fn draw_seek(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    accent: Color,
    opacity: f32,
) {
    let theme = model.theme;
    let seek = geometry.seek;
    let duration = model.player.duration_ms.max(model.progress.duration_ms);
    let position = model
        .progress
        .position_ms
        .min(duration.max(model.progress.position_ms));
    let ratio = if duration > 0 {
        (position as f32 / duration as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    text_face_centered(
        renderer,
        &format_duration(position),
        Rect {
            x: seek.x - 48.0,
            y: seek.y,
            w: 42.0,
            h: seek.h,
        },
        11.0,
        Weight::Normal,
        FontFace::Mono,
        Align::Right,
        fade(secondary_ink(theme), opacity),
    );
    text_face_centered(
        renderer,
        &format_duration(duration),
        Rect {
            x: seek.right() + 6.0,
            y: seek.y,
            w: 42.0,
            h: seek.h,
        },
        11.0,
        Weight::Normal,
        FontFace::Mono,
        Align::Left,
        fade(detail_ink(theme), opacity),
    );
    let middle = seek.y + seek.h * 0.5;
    renderer.draw_rect(
        seek.x,
        middle - 1.5,
        seek.w,
        3.0,
        1.5,
        fade(theme.active, opacity),
    );
    let filled = (seek.w * ratio).max(if duration > 0 { 3.0 } else { 0.0 });
    renderer.draw_rect(
        seek.x,
        middle - 1.5,
        filled,
        3.0,
        1.5,
        fade(accent, opacity),
    );
    let thumb = 7.0;
    renderer.draw_ellipse(
        (seek.x + seek.w * ratio - thumb * 0.5).clamp(seek.x, seek.right() - thumb),
        middle - thumb * 0.5,
        thumb,
        thumb,
        fade(accent, opacity),
    );
}

fn draw_volume(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    accent: Color,
    opacity: f32,
) {
    let theme = model.theme;
    let active_ink = theme.accent_ink;
    let buttons = [
        (
            geometry.sleep_button,
            ControlId::DockSleep,
            "timer",
            model.player.sleep_timer_mode != SleepTimerMode::Off,
        ),
        (
            geometry.settings_button,
            ControlId::DockEqualizer,
            "eq",
            model.settings.equalizer.enabled,
        ),
        (
            geometry.ambient_button,
            ControlId::DockAmbient,
            "moon",
            model.settings.ambient_mode,
        ),
    ];
    for (rect, control, glyph, active) in buttons {
        let hovered = model.hover == Some(control);
        if hovered {
            renderer.draw_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                RADIUS_SM,
                fade(theme.hover, opacity),
            );
        }
        icon_stroked(
            renderer,
            glyph,
            rect.inset((rect.w - ACTION_ICON_SIZE) * 0.5),
            ICON_BUTTON_STROKE,
            fade(
                if active {
                    active_ink
                } else if hovered {
                    theme.text
                } else {
                    secondary_ink(theme)
                },
                opacity,
            ),
        );
    }
    let volume = model.player.volume.clamp(0.0, 1.0);
    let volume_glyph = if volume <= 0.001 {
        "volume-mute"
    } else if volume < 0.5 {
        "volume-low"
    } else {
        "volume"
    };
    let mute_hovered = model.hover == Some(ControlId::NowMute);
    if mute_hovered {
        let rect = geometry.volume_icon;
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            RADIUS_SM,
            fade(theme.hover, opacity),
        );
    }
    icon_stroked(
        renderer,
        volume_glyph,
        geometry
            .volume_icon
            .inset((geometry.volume_icon.w - ACTION_ICON_SIZE) * 0.5),
        ICON_BUTTON_STROKE,
        fade(
            if mute_hovered {
                theme.text
            } else {
                secondary_ink(theme)
            },
            opacity,
        ),
    );
    let slider = geometry.volume_slider;
    let middle = slider.y + slider.h * 0.5;
    renderer.draw_rect(
        slider.x,
        middle - 2.0,
        slider.w,
        4.0,
        2.0,
        fade(theme.active, opacity),
    );
    renderer.draw_rect(
        slider.x,
        middle - 2.0,
        slider.w * volume,
        4.0,
        2.0,
        fade(accent, opacity),
    );
    if model.hover == Some(ControlId::NowVolume) {
        let thumb = 8.0;
        renderer.draw_ellipse(
            (slider.x + slider.w * volume - thumb * 0.5).clamp(slider.x, slider.right() - thumb),
            middle - thumb * 0.5,
            thumb,
            thumb,
            fade(accent, opacity),
        );
    }
}

fn draw_tabs(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    let theme = model.theme;
    let accent = vivid_accent(theme.accent, theme.dark);
    let active = model.now_tab.min(TABS.len() - 1);
    for (index, label) in TABS.into_iter().enumerate() {
        let rect = geometry.tab_rects[index];
        let hovered = model.hover == Some(ControlId::NowTab(index));
        if hovered && index != active {
            renderer.draw_rect(
                rect.x + 2.0,
                rect.y + 3.0,
                rect.w - 4.0,
                rect.h - 6.0,
                6.0,
                theme.hover,
            );
        }
        text_centered_tracked(
            renderer,
            label,
            rect,
            13.0,
            if index == active {
                Weight::Numeric(650)
            } else {
                Weight::Medium
            },
            Align::Center,
            if index == active || hovered {
                theme.text
            } else {
                theme.text_secondary
            },
            0.0,
        );
    }
    let active_rect = geometry.tab_rects[active];
    let width = (active_rect.w * 0.62).min(32.0);
    renderer.draw_rect(
        active_rect.x + (active_rect.w - width) * 0.5,
        active_rect.bottom() - 3.0,
        width,
        3.0,
        1.5,
        accent,
    );
    if model.now_tab == 1 {
        let button = geometry.queue_button;
        let hovered = model.hover == Some(ControlId::NowQueue);
        if hovered {
            renderer.draw_rect(
                button.x,
                button.y,
                button.w,
                button.h,
                RADIUS_SM,
                theme.hover,
            );
        }
        icon_stroked(
            renderer,
            icons::QUEUE,
            button.inset((button.w - ACTION_ICON_SIZE) * 0.5),
            ICON_BUTTON_STROKE,
            if hovered {
                theme.text
            } else {
                secondary_ink(theme)
            },
        );
    }
}

fn active_lyric_index(model: &ViewModel<'_>) -> Option<usize> {
    if model.lyrics.is_empty() {
        return None;
    }
    let position = model.progress.position_ms;
    let mut low = 0usize;
    let mut high = model.lyrics.len();
    while low < high {
        let middle = (low + high) / 2;
        if model.lyrics[middle].time_ms <= position {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low.checked_sub(1)
}

fn lyric_char_width(ch: char, size: f32) -> f32 {
    match ch {
        ' ' | '\t' => size * 0.28,
        'i' | 'l' | 'I' | '!' | '.' | ',' | ':' | ';' | '\'' | '|' => size * 0.28,
        'm' | 'w' | 'M' | 'W' => size * 0.82,
        'A'..='Z' => size * 0.62,
        '0'..='9' => size * 0.56,
        _ => size * 0.52,
    }
}

fn lyric_text_width(text: &str, size: f32, tracking: f32) -> f32 {
    let glyphs: f32 = text.chars().map(|ch| lyric_char_width(ch, size)).sum();
    glyphs + tracking * text.chars().count().saturating_sub(1) as f32
}

fn wrap_lyric(text: &str, max_width: f32, size: f32, tracking: f32) -> Vec<String> {
    let max_width = max_width.max(size * 2.0);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0.0f32;
    for word in text.split_whitespace() {
        let word_width = lyric_text_width(word, size, tracking);
        let space_width = if current.is_empty() {
            0.0
        } else {
            lyric_char_width(' ', size) + tracking * 2.0
        };
        if !current.is_empty() && current_width + space_width + word_width > max_width {
            lines.push(std::mem::take(&mut current));
            current_width = 0.0;
        }
        if word_width > max_width {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
                current_width = 0.0;
            }
            for ch in word.chars() {
                let base = lyric_char_width(ch, size);
                if !current.is_empty() && current_width + base + tracking > max_width {
                    lines.push(std::mem::take(&mut current));
                    current_width = 0.0;
                }
                current_width += base + if current.is_empty() { 0.0 } else { tracking };
                current.push(ch);
            }
        } else {
            if !current.is_empty() {
                current.push(' ');
                current_width += space_width;
            }
            current.push_str(word);
            current_width += word_width;
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

fn lyric_lens_distance(center_y: f32, area: Rect, focus_band: f32) -> f32 {
    let aperture = (focus_band + 14.0).min((area.h - 1.0).max(1.0));
    let delta = center_y - area.y - aperture;
    let span = if delta < 0.0 {
        aperture.max(1.0)
    } else {
        (area.h - aperture).max(1.0)
    };
    let depth = (delta.abs() / span).clamp(0.0, 1.0);
    0.18 + 0.82 * depth * (1.5 - depth * 0.5)
}

fn lyric_emphasis(lens_distance: f32) -> f32 {
    let depth = (1.0 - lens_distance).clamp(0.0, 1.0);
    (0.37 + 0.32 * depth).clamp(0.0, 1.0)
}

fn lyric_blur_radius(lens_distance: f32) -> f32 {
    let depth = ((lens_distance - 0.18) / 0.82).clamp(0.0, 1.0);
    let amount = 0.30 + 0.70 * depth.powf(0.78);
    let shaped = ((amount - 0.30) / 0.70).clamp(0.0, 1.0);
    let raw = 0.77 * shaped * (0.28 + 0.72 * shaped);
    let qml_span = (raw * 25.0).round() / 25.0 * 16.0;
    if qml_span <= 0.0 {
        return 0.0;
    }
    // The QML layer uses MultiEffect's kernel support; the separable tap sum
    // here maps the same blur multiplier to a Gaussian sigma in DIPs. A
    // square-root curve avoids over-sharpening adjacent rows and over-blurring
    // the distant rows.
    2.16 + 1.92 * qml_span.sqrt()
}

fn lyric_stage_mask(center_y: f32, area: Rect) -> f32 {
    let local = center_y - area.y;
    let guard = 7.0_f32.min(area.h * 0.036);
    let top_full = 56.0_f32.min(area.h * 0.24).max(guard + 1.0);
    let bottom_full = 68.0_f32.min(area.h * 0.27).max(guard + 1.0);
    let top = ((local - guard) / (top_full - guard)).clamp(0.0, 1.0);
    let bottom = (((area.h - local) - guard) / (bottom_full - guard)).clamp(0.0, 1.0);
    top.min(bottom)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ActiveWordReveal {
    word: usize,
    progress: f32,
    /// Avance en clústeres visibles (sin espacios) desde el inicio de la
    /// línea; la fracción pinta el glifo activo a medio revelar.
    cut: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct WordTiming {
    time_ms: u64,
    end_ms: Option<u64>,
    start_unit: usize,
    units: usize,
}

fn is_lyric_extend(character: char) -> bool {
    if character.is_ascii() {
        return false;
    }
    matches!(
        character as u32,
        0x0300..=0x036F
            | 0x0483..=0x0489
            | 0x0591..=0x05BD
            | 0x05BF
            | 0x05C1..=0x05C2
            | 0x05C4..=0x05C5
            | 0x05C7
            | 0x0610..=0x061A
            | 0x064B..=0x065F
            | 0x0670
            | 0x06D6..=0x06DC
            | 0x06DF..=0x06E4
            | 0x06E7..=0x06E8
            | 0x06EA..=0x06ED
            | 0x0900..=0x0903
            | 0x093A..=0x094F
            | 0x0951..=0x0957
            | 0x0962..=0x0963
            | 0x0E31
            | 0x0E34..=0x0E3A
            | 0x0E47..=0x0E4E
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200C..=0x200D
            | 0x20D0..=0x20FF
            | 0x1F3FB..=0x1F3FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0xE0020..=0xE007F
            | 0xE0100..=0xE01EF
    )
}

fn is_regional_indicator(character: char) -> bool {
    matches!(character as u32, 0x1F1E6..=0x1F1FF)
}

fn lyric_cluster_end(text: &str, start: usize) -> usize {
    let Some(rest) = text.get(start..) else {
        return text.len();
    };
    let mut chars = rest.char_indices();
    let Some((_, first)) = chars.next() else {
        return start;
    };
    let mut end = start + first.len_utf8();
    let mut previous = first;
    let mut regional_run = usize::from(is_regional_indicator(first));
    for (offset, character) in chars {
        let joins = (previous == '\r' && character == '\n')
            || is_lyric_extend(character)
            || previous == '\u{200D}'
            || (is_regional_indicator(previous)
                && is_regional_indicator(character)
                && !regional_run.is_multiple_of(2));
        if !joins {
            break;
        }
        end = start + offset + character.len_utf8();
        previous = character;
        regional_run = if is_regional_indicator(character) {
            regional_run + 1
        } else {
            0
        };
    }
    end
}

struct LyricClusters<'a> {
    text: &'a str,
    next: usize,
}

impl<'a> Iterator for LyricClusters<'a> {
    type Item = (usize, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.text.len() {
            return None;
        }
        let start = self.next;
        self.next = lyric_cluster_end(self.text, start);
        Some((start, &self.text[start..self.next]))
    }
}

fn lyric_clusters(text: &str) -> LyricClusters<'_> {
    LyricClusters { text, next: 0 }
}

fn is_visible_lyric_cluster(cluster: &str) -> bool {
    !cluster
        .chars()
        .next()
        .is_some_and(|character| character.is_whitespace())
}

fn lyric_cluster_count(text: &str) -> usize {
    lyric_clusters(text).count()
}

fn lyric_visible_cluster_count(text: &str) -> usize {
    lyric_clusters(text)
        .filter(|(_, cluster)| is_visible_lyric_cluster(cluster))
        .count()
}

fn authored_word_timings(text: &str, words: &[LyricWord]) -> Option<Vec<WordTiming>> {
    let mut stream = Vec::new();
    for (_, cluster) in lyric_clusters(text) {
        if is_visible_lyric_cluster(cluster) {
            stream.push(cluster);
        }
    }
    let mut timings = Vec::with_capacity(words.len());
    let mut cursor = 0usize;
    for word in words {
        let mut units = 0usize;
        for (_, cluster) in lyric_clusters(&word.text) {
            if !is_visible_lyric_cluster(cluster) {
                continue;
            }
            if stream.get(cursor + units).copied() != Some(cluster) {
                return None;
            }
            units += 1;
        }
        if units == 0 {
            return None;
        }
        timings.push(WordTiming {
            time_ms: word.time_ms,
            end_ms: word.end_ms,
            start_unit: cursor,
            units,
        });
        cursor += units;
    }
    (cursor == stream.len() && !timings.is_empty()).then_some(timings)
}

fn timed_word_reveal(
    timings: &[WordTiming],
    position: u64,
    next_line_time: Option<u64>,
) -> ActiveWordReveal {
    let mut active = 0usize;
    for (index, timing) in timings.iter().enumerate() {
        if timing.time_ms <= position {
            active = index;
        }
    }
    let timing = timings[active];
    let next = timings.get(active + 1);
    let next_onset = next
        .map(|word| word.time_ms)
        .into_iter()
        .chain(next_line_time)
        .min();
    let fallback = next
        .map(|word| word.time_ms)
        .unwrap_or_else(|| timing.time_ms.saturating_add(600));
    let bounded_end = timing
        .end_ms
        .unwrap_or(fallback)
        .min(next_onset.unwrap_or(u64::MAX));
    let span = bounded_end.saturating_sub(timing.time_ms).max(1);
    let progress = (position.saturating_sub(timing.time_ms) as f32 / span as f32).clamp(0.0, 1.0);
    let cut = timing.start_unit as f32 + progress * timing.units.max(1) as f32;
    ActiveWordReveal {
        word: active,
        progress,
        cut,
    }
}

fn synthesized_word_reveal(
    line: &LyricsLine,
    position: u64,
    next_line_time: Option<u64>,
) -> Option<ActiveWordReveal> {
    let tokens: Vec<&str> = line.text.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let total: usize = tokens
        .iter()
        .map(|token| lyric_cluster_count(token).max(1))
        .sum();
    let span = next_line_time
        .map(|next| next.saturating_sub(line.time_ms))
        .unwrap_or_else(|| (total as u64 * 180).max(3000))
        .clamp(1, 30_000);
    let elapsed = position.saturating_sub(line.time_ms).min(span) as f64 / span as f64;
    let units = elapsed * total as f64;
    let mut passed = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        let weight = lyric_cluster_count(token).max(1);
        if units < (passed + weight) as f64 || index + 1 == tokens.len() {
            let local = ((units - passed as f64) / weight as f64).clamp(0.0, 1.0) as f32;
            return Some(ActiveWordReveal {
                word: index,
                progress: local,
                cut: units.clamp(0.0, total as f64) as f32,
            });
        }
        passed += weight;
    }
    None
}

fn active_word_reveal(model: &ViewModel<'_>, line_index: usize) -> Option<ActiveWordReveal> {
    let line = model.lyrics.get(line_index)?;
    let position = model.progress.position_ms;
    if position < line.time_ms {
        return Some(ActiveWordReveal {
            word: 0,
            progress: 0.0,
            cut: 0.0,
        });
    }
    let next_line_time = model.lyrics.get(line_index + 1).map(|next| next.time_ms);
    let heuristic = model.settings.karaoke_heuristic;
    if !line.words.is_empty() {
        if !heuristic && line.words.iter().all(|word| word.synthetic) {
            return None;
        }
        if let Some(timings) = authored_word_timings(&line.text, &line.words) {
            return Some(timed_word_reveal(&timings, position, next_line_time));
        }
    }
    if heuristic {
        synthesized_word_reveal(line, position, next_line_time)
    } else {
        None
    }
}

fn lyric_draw_width(renderer: &mut Renderer, text: &str, size: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    renderer.measure_text_width(text, size, LYRICS_WEIGHT, FontFace::Ui)
        + LYRICS_TRACKING * lyric_cluster_count(text).saturating_sub(1) as f32
}

fn lyric_blur_sigma(blur: f32) -> f32 {
    let blur = if blur.is_finite() { blur.max(0.0) } else { 0.0 };
    blur * LYRIC_BLUR_SIGMA_FACTOR
}

fn lyric_blur_padding(sigma: f32) -> f32 {
    let sigma = if sigma.is_finite() {
        sigma.max(0.0)
    } else {
        0.0
    };
    (sigma * LYRIC_BLUR_PADDING_SIGMAS).ceil() + 1.0
}

fn lyric_blur_slot(index: usize) -> Option<&'static str> {
    LYRIC_BLUR_SLOTS.get(index).copied()
}

fn lyric_block_visible(block: &LyricBlock, area: Rect) -> bool {
    block.top + block.height >= area.y && block.top <= area.bottom()
}

fn lyric_blur_bounds(area: Rect, block: &LyricBlock, line_height: f32, padding: f32) -> Rect {
    let top = block.top + LYRICS_DRAW_OFFSET;
    let rows = block.lines.len().max(1) as f32;
    let bottom = top + (rows - 1.0) * line_height + line_height * 1.12;
    Rect {
        x: area.x,
        y: top - padding,
        w: area.w,
        h: (bottom - top) + padding * 2.0,
    }
}

struct LyricBlock {
    index: usize,
    lines: Vec<String>,
    is_active: bool,
    top: f32,
    height: f32,
}

struct LayerHash(u64);

impl LayerHash {
    fn new(tag: u64) -> Self {
        Self(0xcbf2_9ce4_8422_2325_u64 ^ tag)
    }

    fn mix(&mut self, value: u64) {
        self.0 ^= value;
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }

    fn mix_f32(&mut self, value: f32) {
        self.mix(u64::from(value.to_bits()));
    }

    fn mix_color(&mut self, color: Color) {
        self.mix_f32(color.r);
        self.mix_f32(color.g);
        self.mix_f32(color.b);
        self.mix_f32(color.a);
    }

    fn mix_text(&mut self, text: &str) {
        self.mix(text.len() as u64);
        for byte in text.bytes() {
            self.mix(u64::from(byte));
        }
    }

    fn finish(self) -> u64 {
        self.0
    }
}

fn backdrop_layer_key(model: &ViewModel<'_>) -> u64 {
    let theme = model.theme;
    let has_color = model.player.track_id.is_some() && rgb_hue_saturation(theme.accent).is_some();
    let mut hash = LayerHash::new(0x4e50_424b);
    hash.mix(theme.dark as u64);
    hash.mix(has_color as u64);
    hash.mix_color(theme.bg);
    hash.mix_color(theme.accent);
    hash.mix_color(theme.ambient);
    hash.mix_f32(model.layout.width);
    hash.mix_f32(model.layout.height);
    hash.mix_f32(model.dpr);
    hash.finish()
}

fn lyrics_layer_key(model: &ViewModel<'_>, area: Rect) -> u64 {
    let mut hash = LayerHash::new(0x4c59_5249);
    hash.mix(match active_lyric_index(model) {
        Some(index) => index as u64 + 1,
        None => 0,
    });
    hash.mix(model.theme.dark as u64);
    hash.mix_color(model.theme.text);
    hash.mix_f32(area.x);
    hash.mix_f32(area.y);
    hash.mix_f32(area.w);
    hash.mix_f32(area.h);
    hash.mix_f32(model.dpr);
    hash.mix(model.lyrics.len() as u64);
    for line in model.lyrics {
        hash.mix_text(&line.text);
    }
    hash.finish()
}

fn lyric_blur_layer_key(
    model: &ViewModel<'_>,
    area: Rect,
    block: &LyricBlock,
    emphasis: f32,
    blur: f32,
) -> u64 {
    let mut hash = LayerHash::new(0x4c59_424c);
    hash.mix(lyrics_layer_key(model, area));
    hash.mix(block.index as u64);
    hash.mix_f32(block.top);
    hash.mix_f32(block.height);
    hash.mix_f32(emphasis);
    hash.mix_f32(blur);
    hash.finish()
}

/// Builds and caches the static offscreen layers used while the immersive
/// player is open. Runs before `begin_frame` because Direct2D requires a
/// target switch outside an active frame.
pub fn prepare_layers(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let backdrop_key = backdrop_layer_key(model);
    renderer.ensure_layer(
        "np_backdrop",
        backdrop_key,
        0.0,
        0.0,
        model.layout.width,
        model.layout.height,
        0.5,
        |renderer| draw_backdrop(renderer, model),
    );
    prepare_lyrics_layer(renderer, model);
}

pub fn release_layers(renderer: &mut Renderer) {
    renderer.remove_layer("np_backdrop");
    for slot in LYRIC_BLUR_SLOTS {
        renderer.remove_layer(slot);
    }
    renderer.release_blur_scratch();
}

fn prepare_lyrics_layer(renderer: &mut Renderer, model: &ViewModel<'_>) {
    if model.now_tab != 0 || model.player.track_id.is_none() || model.lyrics.is_empty() {
        for slot in LYRIC_BLUR_SLOTS {
            renderer.remove_layer(slot);
        }
        return;
    }
    let geometry = geometry(model.layout);
    let area = geometry.lyrics;
    let theme = model.theme;
    let (font_size, line_height, blocks, _anchor) = layout_lyrics(model, area);
    let focus_band = (area.h * 0.34).floor();
    let mut slot_index = 0usize;
    for block in &blocks {
        if block.is_active || !lyric_block_visible(block, area) {
            continue;
        }
        let lens_distance = lyric_lens_distance(block.top + block.height * 0.5, area, focus_band);
        let emphasis = lyric_emphasis(lens_distance);
        let blur = lyric_blur_radius(lens_distance);
        if blur < LYRIC_BLUR_MIN_RADIUS {
            continue;
        }
        let Some(slot) = lyric_blur_slot(slot_index) else {
            break;
        };
        slot_index += 1;
        let sigma = lyric_blur_sigma(blur);
        let padding = lyric_blur_padding(sigma);
        let bounds = lyric_blur_bounds(area, block, line_height, padding);
        let key = lyric_blur_layer_key(model, area, block, emphasis, blur);
        renderer.ensure_blurred_layer(
            slot,
            key,
            bounds.x,
            bounds.y,
            bounds.w,
            bounds.h,
            LYRIC_BLUR_RESOLUTION,
            sigma,
            |renderer| {
                renderer.push_clip(area.x, area.y, area.w, area.h);
                draw_lyric_block(
                    renderer,
                    theme,
                    font_size,
                    line_height,
                    area,
                    block,
                    emphasis,
                    None,
                );
                renderer.pop_clip();
            },
        );
    }
    for slot in LYRIC_BLUR_SLOTS.iter().skip(slot_index) {
        renderer.remove_layer(slot);
    }
}

fn layout_lyrics(model: &ViewModel<'_>, area: Rect) -> (f32, f32, Vec<LyricBlock>, usize) {
    let active = active_lyric_index(model);
    let anchor = active.unwrap_or(0);
    let font_size = (area.w / 19.0).round().clamp(24.0, 38.0);
    let line_height = lyric_line_height(font_size);
    let entry_gap = 16.0;
    let row_extra = 8.0;
    let text_width = (area.w - LYRICS_INSET * 2.0).max(80.0);
    let first = anchor.saturating_sub(4);
    let last = (anchor + 6).min(model.lyrics.len().saturating_sub(1));
    let focus_band = (area.h * 0.34).floor();
    let mut blocks: Vec<LyricBlock> = (first..=last)
        .map(|index| {
            let lines = wrap_lyric(
                &model.lyrics[index].text,
                text_width,
                font_size,
                LYRICS_TRACKING,
            );
            let height = lines.len() as f32 * line_height + row_extra;
            LyricBlock {
                index,
                lines,
                is_active: active == Some(index),
                top: 0.0,
                height,
            }
        })
        .collect();
    let anchor_position = blocks
        .iter()
        .position(|block| block.index == anchor)
        .unwrap_or(0);
    let active_height = blocks
        .get(anchor_position)
        .map_or(line_height, |block| block.height);
    let active_top = area.y + focus_band - (active_height * 0.13).min(focus_band * 0.28);
    if let Some(block) = blocks.get_mut(anchor_position) {
        block.top = active_top;
    }
    for position in (0..anchor_position).rev() {
        let next_top = blocks[position + 1].top;
        let height = blocks[position].height;
        blocks[position].top = next_top - entry_gap - height;
    }
    for position in anchor_position + 1..blocks.len() {
        let previous_bottom = blocks[position - 1].top + blocks[position - 1].height;
        blocks[position].top = previous_bottom + entry_gap;
    }
    (font_size, line_height, blocks, anchor_position)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum RowReveal {
    None,
    Full,
    Partial { byte: usize, fraction: f32 },
}

fn row_reveal(value: &str, stream_start: usize, cut: f32) -> RowReveal {
    let row_units = lyric_visible_cluster_count(value);
    if row_units == 0 || !cut.is_finite() {
        return RowReveal::None;
    }
    let row_end = stream_start + row_units;
    if cut <= stream_start as f32 + 0.001 {
        return RowReveal::None;
    }
    if cut >= row_end as f32 {
        return RowReveal::Full;
    }
    let full = cut.floor() as usize;
    let fraction = (cut - full as f32).clamp(0.0, 1.0);
    let mut stream_index = stream_start;
    for (byte, cluster) in lyric_clusters(value) {
        if !is_visible_lyric_cluster(cluster) {
            continue;
        }
        if stream_index == full {
            return RowReveal::Partial { byte, fraction };
        }
        stream_index += 1;
    }
    RowReveal::Full
}

fn draw_active_lyric_row(
    renderer: &mut Renderer,
    theme: &crate::theme::Theme,
    value: &str,
    bounds: Rect,
    font_size: f32,
    stage: f32,
    reveal: RowReveal,
) {
    let color = theme.text.with_alpha(stage);
    match reveal {
        RowReveal::None => {}
        RowReveal::Full => {
            text_face_tracked(
                renderer,
                value,
                bounds,
                font_size,
                LYRICS_WEIGHT,
                FontFace::Ui,
                Align::Left,
                color,
                LYRICS_TRACKING,
            );
        }
        RowReveal::Partial { byte, fraction } => {
            let prefix = &value[..byte];
            if fraction <= 0.001 {
                if !prefix.is_empty() {
                    text_face_tracked(
                        renderer,
                        prefix,
                        bounds,
                        font_size,
                        LYRICS_WEIGHT,
                        FontFace::Ui,
                        Align::Left,
                        color,
                        LYRICS_TRACKING,
                    );
                }
                return;
            }
            let end = lyric_cluster_end(value, byte);
            let Some(glyph) = value.get(byte..end) else {
                return;
            };
            let mut drawn = String::with_capacity(prefix.len() + glyph.len());
            drawn.push_str(prefix);
            drawn.push_str(glyph);
            let width = (lyric_draw_width(renderer, prefix, font_size)
                + lyric_draw_width(renderer, glyph, font_size) * fraction)
                .clamp(0.0, bounds.w);
            renderer.push_clip(bounds.x, bounds.y, width, bounds.h);
            text_face_tracked(
                renderer,
                &drawn,
                bounds,
                font_size,
                LYRICS_WEIGHT,
                FontFace::Ui,
                Align::Left,
                color,
                LYRICS_TRACKING,
            );
            renderer.pop_clip();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_lyric_block(
    renderer: &mut Renderer,
    theme: &crate::theme::Theme,
    font_size: f32,
    line_height: f32,
    area: Rect,
    block: &LyricBlock,
    emphasis: f32,
    active_reveal: Option<ActiveWordReveal>,
) {
    let text_inset = LYRICS_INSET;
    let text_width = (area.w - LYRICS_INSET * 2.0).max(80.0);
    let dim = if theme.dark { 0.66 } else { 0.74 };
    let mut stream_start = 0usize;
    for (row, value) in block.lines.iter().enumerate() {
        let y = block.top + row as f32 * line_height + LYRICS_DRAW_OFFSET;
        let stage = lyric_stage_mask(y + line_height * 0.5, area);
        let bounds = Rect {
            x: area.x + text_inset,
            y,
            w: text_width,
            h: line_height * 1.12,
        };
        if block.is_active {
            match active_reveal {
                Some(reveal) => {
                    text_face_tracked(
                        renderer,
                        value,
                        bounds,
                        font_size,
                        LYRICS_WEIGHT,
                        FontFace::Ui,
                        Align::Left,
                        theme.text.with_alpha(dim * stage),
                        LYRICS_TRACKING,
                    );
                    let reveal = row_reveal(value, stream_start, reveal.cut);
                    draw_active_lyric_row(renderer, theme, value, bounds, font_size, stage, reveal);
                }
                None => {
                    text_face_tracked(
                        renderer,
                        value,
                        bounds,
                        font_size,
                        LYRICS_WEIGHT,
                        FontFace::Ui,
                        Align::Left,
                        theme.text.with_alpha(stage),
                        LYRICS_TRACKING,
                    );
                }
            }
        } else {
            text_face_tracked(
                renderer,
                value,
                bounds,
                font_size,
                LYRICS_WEIGHT,
                FontFace::Ui,
                Align::Left,
                theme.text.with_alpha(emphasis * stage),
                LYRICS_TRACKING,
            );
        }
        stream_start += lyric_visible_cluster_count(value);
    }
}

fn lyrics_source_label(lyrics: &LyricsResult) -> &'static str {
    if lyrics.created_lyrics {
        return "Fuente: letra generada";
    }
    match lyrics.source {
        LyricsSource::Embedded => "Fuente: etiqueta incrustada",
        LyricsSource::Lrc if lyrics.saved_lrc_path.is_some() => "Fuente: archivo .lrc local",
        LyricsSource::Lrc => "Fuente: LRC guardado",
        LyricsSource::Lrclib => "Fuente: LRCLIB",
        LyricsSource::Plugin => "Fuente: proveedor",
        LyricsSource::None => "Fuente: sin letra",
    }
}

fn restriction_message(reason: LyricsRestriction) -> &'static str {
    match reason {
        LyricsRestriction::NetworkPreferenceDisabled => {
            "Activa «Letras en línea» en Ajustes para buscar una versión."
        }
        LyricsRestriction::InternetPermissionDenied => {
            "El acceso a Internet está desactivado en Ajustes."
        }
        LyricsRestriction::ProtectedLocalLyrics => "Se conserva tu letra guardada.",
    }
}

fn preserved_status_message<'a>(model: &ViewModel<'a>) -> Option<&'a str> {
    match model.lyrics_resolution? {
        LyricsResolution::Restricted {
            reason,
            preserved: Some(_),
            ..
        } => Some(restriction_message(*reason)),
        LyricsResolution::Failed {
            message,
            preserved: Some(_),
            ..
        } => Some(message.as_str()),
        _ => None,
    }
}

fn active_lyrics_result<'a>(model: &ViewModel<'a>) -> Option<&'a LyricsResult> {
    match model.lyrics_resolution? {
        LyricsResolution::Synced { lyrics, .. } => Some(lyrics),
        LyricsResolution::Restricted {
            preserved: Some(lyrics),
            ..
        }
        | LyricsResolution::Failed {
            preserved: Some(lyrics),
            ..
        } if lyrics_has_synced(lyrics) => Some(lyrics),
        _ => None,
    }
}

fn draw_lyrics_source(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    area: Rect,
    lyrics: &LyricsResult,
) {
    if matches!(lyrics.source, LyricsSource::None) && !lyrics.created_lyrics {
        return;
    }
    let width = (area.w - 48.0).clamp(120.0, 230.0);
    text_centered(
        renderer,
        lyrics_source_label(lyrics),
        Rect {
            x: area.right() - width,
            y: area.y - 25.0,
            w: width,
            h: 18.0,
        },
        11.0,
        Weight::Normal,
        Align::Right,
        model.theme.muted,
    );
}

fn draw_lyrics_button(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
    control: ControlId,
) {
    draw_lyrics_button_state(renderer, model, rect, label, control, true);
}

fn draw_lyrics_button_state(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    rect: Rect,
    label: &str,
    control: ControlId,
    enabled: bool,
) {
    let hovered = enabled && model.hover == Some(control);
    let theme = model.theme;
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        rect.h * 0.5,
        if !enabled {
            theme.elevated.with_alpha(0.55)
        } else if hovered {
            theme.hover
        } else {
            theme.elevated
        },
    );
    border(
        renderer,
        rect,
        rect.h * 0.5,
        if hovered {
            theme.accent
        } else if enabled {
            theme.border
        } else {
            theme.border.with_alpha(0.45)
        },
    );
    text_centered(
        renderer,
        label,
        rect,
        12.0,
        Weight::SemiBold,
        Align::Center,
        if enabled {
            theme.text
        } else {
            theme.muted.with_alpha(0.65)
        },
    );
}

fn lyrics_review_available(model: &ViewModel<'_>) -> bool {
    match model.lyrics_resolution {
        Some(LyricsResolution::Empty { .. }) => true,
        Some(
            LyricsResolution::Restricted { preserved, .. }
            | LyricsResolution::Failed { preserved, .. },
        ) => !preserved.as_ref().is_some_and(lyrics_has_content),
        Some(LyricsResolution::Loading { .. } | LyricsResolution::Comparison { .. }) => false,
        Some(_) => model.lyrics.is_empty(),
        None => model.lyrics.is_empty() && model.player.track_id.is_some(),
    }
}

fn lyrics_review_rect(geometry: &NowGeometry) -> Rect {
    let left = geometry.lyrics_refresh.x;
    let right = geometry.lyrics_edit.right();
    Rect {
        x: left,
        y: geometry.lyrics_edit.y,
        w: (right - left).max(0.0),
        h: geometry.lyrics_edit.h,
    }
}

fn lyrics_review_menu_rects(geometry: &NowGeometry) -> [Rect; 3] {
    let toggle = lyrics_review_rect(geometry);
    let width = 232.0_f32.min((geometry.lyrics.w - 16.0).max(170.0));
    let x = (toggle.right() - width).max(geometry.lyrics.x + 8.0);
    let y = toggle.bottom() + 6.0;
    [
        Rect {
            x,
            y,
            w: width,
            h: 32.0,
        },
        Rect {
            x,
            y: y + 34.0,
            w: width,
            h: 32.0,
        },
        Rect {
            x,
            y: y + 68.0,
            w: width,
            h: 32.0,
        },
    ]
}

fn lyrics_unavailable_action_rects(area: Rect) -> (Rect, Rect, Rect) {
    let center_x = area.x + area.w * 0.5;
    let top = area.y + (area.h * 0.18).max(18.0);
    (
        Rect {
            x: center_x - 95.0,
            y: top + 66.0,
            w: 190.0,
            h: 38.0,
        },
        Rect {
            x: center_x - 82.0,
            y: top + 136.0,
            w: 164.0,
            h: 28.0,
        },
        Rect {
            x: center_x - 105.0,
            y: top + 194.0,
            w: 210.0,
            h: 36.0,
        },
    )
}

fn whisper_model_label(model: &ViewModel<'_>) -> String {
    let selected = model
        .local_align_status
        .and_then(|status| status.whisper_models.iter().find(|row| row.selected));
    if let Some(row) = selected {
        if row.label.to_ascii_lowercase().starts_with("whisper") {
            return row.label.clone();
        }
        return format!("Whisper {}", row.label);
    }
    if model.settings.whisper_model_id.trim().is_empty() {
        "Whisper automático".to_owned()
    } else {
        model.settings.whisper_model_id.clone()
    }
}

fn lyrics_generate_label(model: &ViewModel<'_>) -> &'static str {
    let Some(status) = model.local_align_status else {
        return "Generar letra";
    };
    let state = status.state.to_ascii_lowercase();
    if matches!(state.as_str(), "downloading" | "extracting") {
        "Cancelar descarga"
    } else if status.ready || !status.supported {
        "Generar letra"
    } else if !model.settings.internet_enabled {
        "Activar Internet"
    } else {
        "Descargar motor"
    }
}

fn lyrics_generate_hint(model: &ViewModel<'_>, fallback: &str) -> String {
    let Some(status) = model.local_align_status else {
        return fallback.to_owned();
    };
    let state = status.state.to_ascii_lowercase();
    if state == "downloading" {
        if let Some(percent) =
            (status.downloaded_bytes.min(status.total_bytes) * 100).checked_div(status.total_bytes)
        {
            return format!("Descargando el modelo · {} %", percent as u32);
        }
    }
    if state == "extracting" {
        return "Instalando los archivos del modelo…".to_owned();
    }
    if state == "downloading" {
        return "Preparando la descarga del motor…".to_owned();
    }
    if let Some(error) = status
        .error
        .as_deref()
        .filter(|message| !message.trim().is_empty())
    {
        return format!("No se pudo preparar el motor. {error}");
    }
    if let Some(selected) = status.whisper_models.iter().find(|row| row.selected) {
        if !selected.allowed {
            return selected
                .reason
                .clone()
                .unwrap_or_else(|| "El modelo elegido no es compatible con este equipo.".into());
        }
    }
    if !status.supported {
        return "La generación automática está disponible solo en Windows.".to_owned();
    }
    if !status.ready {
        if !model.settings.internet_enabled {
            return "Activa Internet en Ajustes para descargar el motor de letras local."
                .to_owned();
        }
        return "Descarga el motor una vez para generar letras desde el audio.".to_owned();
    }
    fallback.to_owned()
}

fn draw_lyrics_unavailable(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    detail: &str,
) {
    let theme = model.theme;
    let area = geometry.lyrics;
    let top = area.y + (area.h * 0.18).max(18.0);
    text_centered(
        renderer,
        "La letra no está disponible en esta fuente",
        Rect {
            x: area.x + 14.0,
            y: top,
            w: area.w - 28.0,
            h: 24.0,
        },
        14.5,
        Weight::SemiBold,
        Align::Center,
        theme.text_secondary,
    );
    text_centered(
        renderer,
        &ellipsis(detail, 96),
        Rect {
            x: area.x + 18.0,
            y: top + 27.0,
            w: area.w - 36.0,
            h: 22.0,
        },
        12.2,
        Weight::Normal,
        Align::Center,
        theme.muted,
    );
    let (generate, models, online) = lyrics_unavailable_action_rects(area);
    draw_lyrics_button(
        renderer,
        model,
        generate,
        lyrics_generate_label(model),
        ControlId::LyricsGenerate,
    );
    let hint = lyrics_generate_hint(
        model,
        "Crea la letra a partir del audio. Puedes revisar el borrador antes de guardarlo.",
    );
    text_centered(
        renderer,
        &format!("Modelo de voz: {}", whisper_model_label(model)),
        Rect {
            x: area.x + 14.0,
            y: top + 111.0,
            w: area.w - 28.0,
            h: 18.0,
        },
        12.0,
        Weight::Medium,
        Align::Center,
        theme.text_secondary,
    );
    text_centered(
        renderer,
        &ellipsis(&hint, 94),
        Rect {
            x: area.x + 16.0,
            y: top + 168.0,
            w: area.w - 32.0,
            h: 18.0,
        },
        11.2,
        Weight::Normal,
        Align::Center,
        theme.muted,
    );
    draw_lyrics_button(
        renderer,
        model,
        models,
        "Modelos y ajustes",
        ControlId::LyricsModels,
    );
    draw_lyrics_button(
        renderer,
        model,
        online,
        "Buscar letra en línea",
        ControlId::LyricsOnlineSearch,
    );
    if let Some(retry) = lyrics_retry_rect(model, area) {
        draw_lyrics_button(renderer, model, retry, "Reintentar", ControlId::LyricsRetry);
    }
}

fn draw_lyrics_toolbar(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    if lyrics_review_available(model) {
        let rect = lyrics_review_rect(geometry);
        let hovered =
            model.ui.lyrics_review_open || model.hover == Some(ControlId::LyricsReviewMenu);
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            rect.h * 0.5,
            if hovered {
                model.theme.hover
            } else {
                model.theme.elevated
            },
        );
        border(
            renderer,
            rect,
            rect.h * 0.5,
            if hovered {
                model.theme.accent
            } else {
                model.theme.border
            },
        );
        text_centered(
            renderer,
            "Revisar letra  ▾",
            rect,
            12.0,
            Weight::SemiBold,
            Align::Center,
            model.theme.text,
        );
        return;
    }
    draw_lyrics_button(
        renderer,
        model,
        geometry.lyrics_refresh,
        "Actualizar",
        ControlId::LyricsRefresh,
    );
    draw_lyrics_button(
        renderer,
        model,
        geometry.lyrics_compare,
        "Versiones",
        ControlId::LyricsCompare,
    );
    draw_lyrics_button(
        renderer,
        model,
        geometry.lyrics_edit,
        "Editar",
        ControlId::LyricsEdit,
    );
}

fn draw_lyrics_notice(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    title: &str,
    detail: &str,
    retry: bool,
) {
    let theme = model.theme;
    let area = geometry.lyrics;
    let center_y = area.y + area.h * 0.34;
    icon(
        renderer,
        icons::LYRICS,
        centered_rect(area.x + area.w * 0.5, center_y, 42.0),
        theme.muted,
    );
    text_centered(
        renderer,
        title,
        Rect {
            x: area.x + 12.0,
            y: center_y + 32.0,
            w: area.w - 24.0,
            h: 28.0,
        },
        15.0,
        Weight::SemiBold,
        Align::Center,
        theme.text_secondary,
    );
    text_centered(
        renderer,
        &ellipsis(detail, 92),
        Rect {
            x: area.x + 20.0,
            y: center_y + 62.0,
            w: area.w - 40.0,
            h: 24.0,
        },
        12.5,
        Weight::Normal,
        Align::Center,
        theme.muted,
    );
    if retry {
        if let Some(rect) = lyrics_retry_rect(model, area) {
            draw_lyrics_button(renderer, model, rect, "Reintentar", ControlId::LyricsRetry);
        }
    }
}

fn draw_preserved_lyrics_banner(renderer: &mut Renderer, model: &ViewModel<'_>, area: Rect) {
    let Some(message) = preserved_status_message(model) else {
        return;
    };
    let theme = model.theme;
    let rect = Rect {
        x: area.x + 8.0,
        y: area.bottom() - 40.0,
        w: area.w - 16.0,
        h: 36.0,
    };
    let alpha = if theme.dark { 0.88 } else { 0.94 };
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        9.0,
        theme.elevated.with_alpha(alpha),
    );
    border(renderer, rect, 9.0, theme.border);
    let retry = lyrics_retry_rect(model, area);
    let text_width = retry
        .map(|button| (button.x - rect.x - 16.0).max(120.0))
        .unwrap_or(rect.w - 24.0);
    text_centered(
        renderer,
        &ellipsis(message, 84),
        Rect {
            x: rect.x + 12.0,
            y: rect.y,
            w: text_width,
            h: rect.h,
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    if let Some(button) = retry {
        draw_lyrics_button(
            renderer,
            model,
            button,
            "Reintentar",
            ControlId::LyricsRetry,
        );
    }
}

fn draw_plain_lyrics(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    area: Rect,
    lyrics: &LyricsResult,
    with_banner: bool,
) {
    let theme = model.theme;
    let text_width = (area.w - LYRICS_INSET * 2.0).max(80.0);
    let font_size = 17.0;
    let line_height = 26.0;
    let reserved = if with_banner { 56.0 } else { 18.0 };
    let max_rows = ((area.h - reserved) / line_height).floor().max(1.0) as usize;
    let mut drawn = 0usize;
    renderer.push_clip(area.x, area.y, area.w, area.h);
    let mut y = area.y + 8.0;
    'paragraphs: for paragraph in lyrics.text.lines() {
        for line in wrap_lyric(paragraph, text_width, font_size, 0.0) {
            if drawn >= max_rows {
                break 'paragraphs;
            }
            text(
                renderer,
                &line,
                Rect {
                    x: area.x + LYRICS_INSET,
                    y,
                    w: text_width,
                    h: line_height,
                },
                font_size,
                Weight::Normal,
                Align::Left,
                theme.text_secondary,
            );
            y += line_height;
            drawn += 1;
        }
    }
    renderer.pop_clip();
    draw_lyrics_source(renderer, model, area, lyrics);
    if with_banner {
        draw_preserved_lyrics_banner(renderer, model, area);
    }
}

fn draw_lyrics_comparison(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    area: Rect,
    candidates: &[ciacco_core::models::LyricsCandidate],
) {
    let theme = model.theme;
    let heading = Rect {
        x: area.x + LYRICS_INSET,
        y: area.y + 6.0,
        w: area.w - LYRICS_INSET * 2.0,
        h: 26.0,
    };
    text_centered(
        renderer,
        &format!("{} versiones encontradas", candidates.len()),
        heading,
        15.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    text_centered(
        renderer,
        "Elige una versión para aplicarla y guardarla en esta pista.",
        Rect {
            y: heading.y + 25.0,
            h: 20.0,
            ..heading
        },
        12.0,
        Weight::Normal,
        Align::Left,
        theme.muted,
    );
    let rects = comparison_candidate_rects(area, candidates.len());
    for (index, rect) in rects.iter().copied().enumerate() {
        let Some(candidate) = candidates.get(index) else {
            continue;
        };
        let hovered = model.hover == Some(ControlId::LyricsVersion(index));
        renderer.draw_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            10.0,
            if hovered { theme.hover } else { theme.elevated },
        );
        border(
            renderer,
            rect,
            10.0,
            if hovered { theme.accent } else { theme.border },
        );
        let title = if candidate.title.trim().is_empty() {
            "Versión sin título"
        } else {
            candidate.title.trim()
        };
        text_centered(
            renderer,
            &ellipsis(title, 42),
            Rect {
                x: rect.x + 14.0,
                y: rect.y + 5.0,
                w: rect.w - 160.0,
                h: 20.0,
            },
            13.2,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        let mut metadata = String::new();
        if !candidate.artist.trim().is_empty() {
            metadata.push_str(candidate.artist.trim());
        }
        if !candidate.album.trim().is_empty() {
            if !metadata.is_empty() {
                metadata.push_str(" · ");
            }
            metadata.push_str(candidate.album.trim());
        }
        if let Some(duration) = candidate.duration_ms {
            if !metadata.is_empty() {
                metadata.push_str(" · ");
            }
            metadata.push_str(&format_duration(duration));
        }
        if metadata.is_empty() {
            metadata.push_str("Sin metadatos de grabación");
        }
        text_centered(
            renderer,
            &ellipsis(&metadata, 52),
            Rect {
                x: rect.x + 14.0,
                y: rect.y + 25.0,
                w: rect.w - 160.0,
                h: 19.0,
            },
            11.8,
            Weight::Normal,
            Align::Left,
            theme.text_secondary,
        );
        let quality = if candidate.lyrics.has_word_timing {
            "Palabras"
        } else if candidate.lyrics.is_synced && !candidate.lyrics.lines.is_empty() {
            "Sincronizada"
        } else {
            "Texto plano"
        };
        text_centered(
            renderer,
            quality,
            Rect {
                x: rect.right() - 126.0,
                y: rect.y,
                w: 112.0,
                h: rect.h,
            },
            11.5,
            Weight::Medium,
            Align::Right,
            theme.text_secondary,
        );
    }
    if candidates.len() > rects.len() {
        let remaining = candidates.len() - rects.len();
        text_centered(
            renderer,
            &format!("… y {remaining} versiones más"),
            Rect {
                x: area.x + LYRICS_INSET,
                y: area.bottom() - 28.0,
                w: area.w - LYRICS_INSET * 2.0,
                h: 20.0,
            },
            11.5,
            Weight::Normal,
            Align::Left,
            theme.muted,
        );
    }
}

fn draw_lyrics_editor(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    let theme = model.theme;
    let editor = lyrics_editor_geometry(geometry);
    let mode = lyrics_editor_mode(model);
    let restore_confirmation = mode == LyricsEditorMode::RestoreConfirm;
    let discard_confirmation = mode == LyricsEditorMode::DiscardConfirm;
    renderer.draw_rect(
        editor.panel.x,
        editor.panel.y,
        editor.panel.w,
        editor.panel.h,
        16.0,
        theme
            .elevated
            .with_alpha(if theme.dark { 0.98 } else { 0.99 }),
    );
    border(renderer, editor.panel, 16.0, theme.border);
    text(
        renderer,
        if model.ui.lyrics_editor_generated {
            "Revisar borrador de letra"
        } else {
            "Editar letra"
        },
        editor.title,
        20.0,
        Weight::SemiBold,
        Align::Left,
        theme.text,
    );
    if let Some(notice) = lyrics_editor_notice_text(model, editor.notice.w) {
        renderer.push_clip(
            editor.notice.x,
            editor.notice.y,
            editor.notice.w,
            editor.notice.h,
        );
        text_centered(
            renderer,
            &notice,
            editor.notice,
            12.0,
            Weight::Medium,
            Align::Right,
            theme.accent,
        );
        renderer.pop_clip();
    }
    text(
        renderer,
        lyrics_editor_subtitle(mode),
        editor.subtitle,
        12.0,
        Weight::Normal,
        Align::Left,
        theme.text_secondary,
    );
    renderer.draw_rect(
        editor.text_area.x,
        editor.text_area.y,
        editor.text_area.w,
        editor.text_area.h,
        10.0,
        theme.bg.with_alpha(if theme.dark { 0.68 } else { 0.56 }),
    );
    border(renderer, editor.text_area, 10.0, theme.border);

    let draft = &model.ui.lyrics_editor_draft;
    let placeholder = mode == LyricsEditorMode::Edit && draft.is_empty();
    let text_width = (editor.text_area.w - 24.0).max(80.0);
    let max_rows = (((editor.text_area.h - 18.0) / EDITOR_LINE_HEIGHT)
        .floor()
        .max(1.0)) as usize;
    renderer.push_clip(
        editor.text_area.x,
        editor.text_area.y,
        editor.text_area.w,
        editor.text_area.h,
    );
    if restore_confirmation {
        for (row, line) in RESTORE_CONFIRM_LINES.iter().enumerate().take(max_rows) {
            text(
                renderer,
                line,
                Rect {
                    x: editor.text_area.x + 12.0,
                    y: editor.text_area.y + 8.0 + row as f32 * EDITOR_LINE_HEIGHT,
                    w: text_width,
                    h: EDITOR_LINE_HEIGHT,
                },
                EDITOR_FONT_SIZE,
                Weight::Normal,
                Align::Left,
                theme.warning,
            );
        }
    } else if discard_confirmation {
        for (row, line) in DISCARD_CONFIRM_LINES.iter().enumerate().take(max_rows) {
            text(
                renderer,
                line,
                Rect {
                    x: editor.text_area.x + 12.0,
                    y: editor.text_area.y + 8.0 + row as f32 * EDITOR_LINE_HEIGHT,
                    w: text_width,
                    h: EDITOR_LINE_HEIGHT,
                },
                EDITOR_FONT_SIZE,
                Weight::Normal,
                Align::Left,
                theme.warning,
            );
        }
    } else if placeholder {
        text(
            renderer,
            "Escribe aquí la letra en formato LRC…",
            Rect {
                x: editor.text_area.x + 12.0,
                y: editor.text_area.y + 8.0,
                w: text_width,
                h: EDITOR_LINE_HEIGHT,
            },
            EDITOR_FONT_SIZE,
            Weight::Normal,
            Align::Left,
            theme.muted,
        );
    } else {
        let cursor = model.ui.lyrics_editor_cursor.min(draft.len());
        let selection = model.ui.lyrics_editor_selection.as_ref();
        let rows = lyrics_editor_rows(draft, model.ui.lyrics_editor_scroll, text_width, max_rows);
        for (row_index, (start, line_len, range, row_text)) in rows.iter().enumerate() {
            let y = editor.text_area.y + 8.0 + row_index as f32 * EDITOR_LINE_HEIGHT;
            let row_x = editor.text_area.x + 12.0;
            let global_start = *start + range.start;
            let global_end = *start + range.end;
            if let Some(selection) = selection {
                let sel_start = selection.start.max(global_start);
                let sel_end = selection.end.min(global_end);
                if sel_start < sel_end {
                    let x1 = row_x
                        + renderer.measure_text_width(
                            &row_text[..sel_start - global_start],
                            EDITOR_FONT_SIZE,
                            Weight::Normal,
                            FontFace::Ui,
                        );
                    let x2 = row_x
                        + renderer.measure_text_width(
                            &row_text[..sel_end - global_start],
                            EDITOR_FONT_SIZE,
                            Weight::Normal,
                            FontFace::Ui,
                        );
                    renderer.draw_rect(
                        x1,
                        y,
                        (x2 - x1).max(2.0),
                        EDITOR_LINE_HEIGHT - 3.0,
                        2.0,
                        theme.accent.with_alpha(0.32),
                    );
                }
            }
            text(
                renderer,
                row_text,
                Rect {
                    x: row_x,
                    y,
                    w: text_width,
                    h: EDITOR_LINE_HEIGHT,
                },
                EDITOR_FONT_SIZE,
                Weight::Normal,
                Align::Left,
                theme.text,
            );
            let at_line_end =
                range.end == *line_len || (range.start == range.end && *line_len == range.end);
            let cursor_here = cursor >= global_start
                && (cursor < global_end || (cursor == global_end && at_line_end));
            if cursor_here {
                let x = row_x
                    + renderer.measure_text_width(
                        &row_text[..cursor - global_start],
                        EDITOR_FONT_SIZE,
                        Weight::Normal,
                        FontFace::Ui,
                    );
                renderer.draw_rect(x, y + 1.0, 2.0, EDITOR_LINE_HEIGHT - 4.0, 1.0, theme.text);
            }
        }
    }
    renderer.pop_clip();

    if let Some(error) = model.ui.lyrics_editor_error.as_deref() {
        text_centered(
            renderer,
            &ellipsis(error, 108),
            Rect {
                x: editor.panel.x + 18.0,
                y: editor.save.y - 28.0,
                w: editor.save.w + 12.0,
                h: 22.0,
            },
            12.0,
            Weight::Medium,
            Align::Left,
            theme.warning,
        );
    }
    for button in lyrics_editor_buttons(model, &editor) {
        draw_lyrics_button_state(
            renderer,
            model,
            button.rect,
            button.label,
            button.control,
            button.enabled,
        );
    }
}

fn draw_lyrics(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    draw_lyrics_body(renderer, model, geometry);
    draw_lyrics_review_menu(renderer, model, geometry);
}

fn draw_lyrics_review_menu(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    if !model.ui.lyrics_review_open || !lyrics_review_available(model) {
        return;
    }
    let theme = model.theme;
    let rows = lyrics_review_menu_rects(geometry);
    let panel = Rect {
        x: rows[0].x - 8.0,
        y: rows[0].y - 8.0,
        w: rows[0].w + 16.0,
        h: rows[2].bottom() - rows[0].y + 16.0,
    };
    renderer.draw_rect(
        panel.x,
        panel.y,
        panel.w,
        panel.h,
        12.0,
        theme
            .elevated
            .with_alpha(if theme.dark { 0.97 } else { 0.99 }),
    );
    border(renderer, panel, 12.0, theme.border_strong);
    let labels = [
        ("Generar letra desde el audio", ControlId::LyricsGenerate),
        ("Buscar letra en línea", ControlId::LyricsOnlineSearch),
        ("Ver versiones en LRCLIB", ControlId::LyricsCompare),
    ];
    for (index, (label, control)) in labels.into_iter().enumerate() {
        let row = rows[index];
        if model.hover == Some(control) {
            renderer.draw_rect(row.x, row.y, row.w, row.h, 8.0, theme.hover);
        }
        text(
            renderer,
            label,
            Rect {
                x: row.x + 12.0,
                y: row.y,
                w: row.w - 24.0,
                h: row.h,
            },
            12.2,
            Weight::Medium,
            Align::Left,
            theme.text,
        );
    }
}

fn draw_lyrics_body(renderer: &mut Renderer, model: &ViewModel<'_>, geometry: &NowGeometry) {
    let theme = model.theme;
    let area = geometry.lyrics;
    draw_lyrics_toolbar(renderer, model, geometry);
    if let Some(resolution) = model.lyrics_resolution {
        match resolution {
            LyricsResolution::Loading { intent, .. } => {
                draw_lyrics_notice(
                    renderer,
                    model,
                    geometry,
                    if *intent == ciacco_core::integrations::lyrics::LyricsIntent::Compare {
                        "Comparando versiones…"
                    } else {
                        "Cargando letra…"
                    },
                    "Buscando fuentes locales y en línea según tus ajustes.",
                    false,
                );
                return;
            }
            LyricsResolution::Empty { .. } => {
                draw_lyrics_unavailable(
                    renderer,
                    model,
                    geometry,
                    "No se encontró una letra local ni una coincidencia en línea.",
                );
                return;
            }
            LyricsResolution::Restricted {
                reason, preserved, ..
            } => {
                if let Some(preserved) = preserved
                    .as_ref()
                    .filter(|result| lyrics_has_content(result))
                {
                    if !lyrics_has_synced(preserved) {
                        draw_plain_lyrics(renderer, model, area, preserved, true);
                        return;
                    }
                } else {
                    draw_lyrics_unavailable(
                        renderer,
                        model,
                        geometry,
                        restriction_message(*reason),
                    );
                    return;
                }
            }
            LyricsResolution::Failed {
                message, preserved, ..
            } => {
                if let Some(preserved) = preserved
                    .as_ref()
                    .filter(|result| lyrics_has_content(result))
                {
                    if !lyrics_has_synced(preserved) {
                        draw_plain_lyrics(renderer, model, area, preserved, true);
                        return;
                    }
                } else {
                    draw_lyrics_unavailable(renderer, model, geometry, message);
                    return;
                }
            }
            LyricsResolution::Plain { lyrics, .. } => {
                if lyrics_has_content(lyrics) {
                    draw_plain_lyrics(renderer, model, area, lyrics, false);
                } else {
                    draw_lyrics_unavailable(
                        renderer,
                        model,
                        geometry,
                        "La fuente devolvió un texto vacío.",
                    );
                }
                return;
            }
            LyricsResolution::Comparison { candidates, .. } => {
                if candidates.is_empty() {
                    draw_lyrics_notice(
                        renderer,
                        model,
                        geometry,
                        "Sin versiones disponibles",
                        "No hay coincidencias para esta grabación.",
                        false,
                    );
                } else {
                    draw_lyrics_comparison(renderer, model, area, candidates);
                }
                return;
            }
            LyricsResolution::Synced { .. } => {}
        }
    }
    if model.lyrics.is_empty() {
        draw_lyrics_unavailable(
            renderer,
            model,
            geometry,
            "La letra aparecerá aquí cuando esté disponible.",
        );
        return;
    }

    let active = active_lyric_index(model);
    let active_reveal = active.and_then(|index| active_word_reveal(model, index));
    let (font_size, line_height, blocks, anchor_position) = layout_lyrics(model, area);
    let focus_band = (area.h * 0.34).floor();

    renderer.push_clip(area.x, area.y, area.w, area.h);
    let mut slot_index = 0usize;
    for block in &blocks {
        if block.is_active || !lyric_block_visible(block, area) {
            continue;
        }
        let lens_distance = lyric_lens_distance(block.top + block.height * 0.5, area, focus_band);
        let emphasis = lyric_emphasis(lens_distance);
        let blur = lyric_blur_radius(lens_distance);
        let drawn = if blur < LYRIC_BLUR_MIN_RADIUS {
            false
        } else if let Some(slot) = lyric_blur_slot(slot_index) {
            slot_index += 1;
            let key = lyric_blur_layer_key(model, area, block, emphasis, blur);
            renderer.draw_layer(slot, key, 1.0)
        } else {
            false
        };
        if !drawn {
            draw_lyric_block(
                renderer,
                theme,
                font_size,
                line_height,
                area,
                block,
                emphasis,
                None,
            );
        }
    }
    if let Some(block) = blocks.get(anchor_position) {
        if block.is_active && lyric_block_visible(block, area) {
            draw_lyric_block(
                renderer,
                theme,
                font_size,
                line_height,
                area,
                block,
                1.0,
                active_reveal,
            );
        }
    }
    renderer.pop_clip();
    if let Some(lyrics) = active_lyrics_result(model) {
        draw_lyrics_source(renderer, model, area, lyrics);
    }
    draw_preserved_lyrics_banner(renderer, model, area);
}

fn draw_queue_tab(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let list = geometry.queue_list;
    let start = model.player.queue_index.saturating_add(1);
    if start >= model.queue.len() {
        icon(
            renderer,
            icons::QUEUE,
            centered_rect(list.x + list.w * 0.5, list.y + list.h * 0.40, 38.0),
            theme.muted,
        );
        text(
            renderer,
            "No hay más canciones en la cola",
            Rect {
                x: list.x,
                y: list.y + list.h * 0.40 + 30.0,
                w: list.w,
                h: 26.0,
            },
            14.0,
            Weight::Normal,
            Align::Center,
            theme.text_secondary,
        );
        return;
    }
    let remaining = queue_remaining(model);
    let content_height = remaining as f32 * QUEUE_ROW_PITCH - QUEUE_ROW_SPACING;
    let max_scroll = (content_height - list.h).max(0.0);
    let scroll = model.scroll.queue.clamp(0.0, max_scroll);
    renderer.push_clip(list.x, list.y, list.w, list.h);
    for row in 0..remaining {
        let queue_index = start + row;
        let y = list.y + row as f32 * QUEUE_ROW_PITCH - scroll;
        if y + QUEUE_ROW_HEIGHT < list.y || y > list.bottom() {
            continue;
        }
        let Some(item) = model.queue.get(queue_index) else {
            continue;
        };
        let rect = Rect {
            x: list.x,
            y,
            w: list.w,
            h: QUEUE_ROW_HEIGHT,
        };
        let action_hovered = matches!(
            model.hover,
            Some(
                ControlId::QueueRemove(i)
                    | ControlId::QueueMoveUp(i)
                    | ControlId::QueueMoveDown(i)
            ) if i == queue_index
        );
        let (up_action, down_action, remove_action) = np_queue_action_rects(rect);
        let hovered = model.hover == Some(ControlId::QueueRow(queue_index)) || action_hovered;
        if hovered {
            renderer.draw_rect(rect.x, rect.y, rect.w, rect.h, RADIUS_SM, theme.hover);
        }
        let cover = Rect {
            x: rect.x + 4.0,
            y: rect.y + (rect.h - 34.0) * 0.5,
            w: 34.0,
            h: 34.0,
        };
        let artwork = model
            .library
            .tracks
            .iter()
            .find(|track| track.track.id == item.track_id)
            .and_then(|track| track.artwork_path.as_deref());
        let pixels = raster_pixels(cover.w, model.dpr, 1.0);
        if let Some(id) = artwork.and_then(|path| covers(Some(path), pixels)) {
            renderer.draw_rounded_texture(
                id,
                cover.x,
                cover.y,
                cover.w,
                cover.h,
                QUEUE_COVER_RADIUS,
            );
        } else {
            renderer.draw_rect(
                cover.x,
                cover.y,
                cover.w,
                cover.h,
                QUEUE_COVER_RADIUS,
                theme.cover_bg,
            );
            icon(renderer, icons::MUSIC, cover.inset(9.0), theme.muted);
        }
        let title_x = rect.x + 50.0;
        let action_gutter = (rect.right() - up_action.x + 4.0).max(76.0);
        let artist_w = 88.0f32.min(rect.w * 0.24);
        let title_w = (rect.w - 50.0 - artist_w - action_gutter - 18.0).max(60.0);
        text_centered(
            renderer,
            &fit_text(&item.title, 13.0, title_w),
            Rect {
                x: title_x,
                y: rect.y,
                w: title_w,
                h: rect.h,
            },
            13.0,
            Weight::Normal,
            Align::Left,
            theme.text,
        );
        text_centered(
            renderer,
            &fit_text(&item.artist, 12.0, artist_w),
            Rect {
                x: up_action.x - 8.0 - artist_w,
                y: rect.y,
                w: artist_w,
                h: rect.h,
            },
            12.0,
            Weight::Normal,
            Align::Right,
            theme.text_secondary,
        );
        draw_np_queue_action(
            renderer,
            model,
            up_action,
            ControlId::QueueMoveUp(queue_index),
            queue_index > 0,
        );
        draw_np_queue_action(
            renderer,
            model,
            down_action,
            ControlId::QueueMoveDown(queue_index),
            queue_index + 1 < model.queue.len(),
        );
        draw_np_queue_action(
            renderer,
            model,
            remove_action,
            ControlId::QueueRemove(queue_index),
            true,
        );
    }
    renderer.pop_clip();
}

fn hue_for(text: &str) -> f32 {
    let mut hash: u32 = 0;
    for byte in text.to_lowercase().as_bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(u32::from(*byte)) % 360;
    }
    hash as f32 / 360.0
}

fn draw_artist_tab(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    geometry: &NowGeometry,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let pane = geometry.panel;
    let profile = Rect {
        x: pane.x,
        y: pane.y + 12.0,
        w: (pane.w - 16.0).max(1.0),
        h: (pane.h - 12.0).max(1.0),
    };
    let compact = profile.w < 520.0;
    let tall = profile.w < 338.0;
    let artist = if model.player.artist.trim().is_empty() {
        "Artista desconocido"
    } else {
        model.player.artist.trim()
    };
    let hue = hue_for(artist);
    let face = if compact {
        98.0
    } else {
        (profile.w * 0.225).round().min(156.0)
    };
    let top = profile.y + if compact { 8.0 } else { 18.0 };
    let portrait = Rect {
        x: profile.x,
        y: top,
        w: face,
        h: face,
    };
    let identity_x = if tall {
        profile.x
    } else {
        portrait.right() + if compact { 14.0 } else { 23.0 }
    };
    let identity_w = (profile.right() - identity_x).max(1.0);

    let artwork = model.library.tracks.iter().find_map(|row| {
        row.track
            .artists
            .iter()
            .any(|value| value.eq_ignore_ascii_case(artist))
            .then_some(row.artwork_path.as_deref())
            .flatten()
            .filter(|path| !path.is_empty())
    });
    let pixels = raster_pixels(portrait.w, model.dpr, 1.0);
    if let Some(id) = artwork.and_then(|path| covers(Some(path), pixels)) {
        let corner = (portrait.w * 0.12).round();
        renderer.draw_rounded_texture(id, portrait.x, portrait.y, portrait.w, portrait.h, corner);
        border(renderer, portrait, corner, theme.glass_border);
    } else {
        let top_color = hsl_color(
            hue,
            if theme.dark { 0.44 } else { 0.38 },
            if theme.dark { 0.30 } else { 0.84 },
        );
        let bottom_color = hsl_color(
            (hue + 0.08).rem_euclid(1.0),
            if theme.dark { 0.36 } else { 0.30 },
            if theme.dark { 0.16 } else { 0.73 },
        );
        renderer.draw_gradient_v(
            portrait.x,
            portrait.y,
            portrait.w,
            portrait.h,
            portrait.w * 0.5,
            top_color,
            bottom_color,
        );
        let initial = artist
            .chars()
            .next()
            .map(|ch| ch.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "?".into());
        renderer.draw_text_vcenter(
            &initial,
            portrait.x,
            portrait.y,
            portrait.w,
            portrait.h,
            portrait.w * 0.34,
            Weight::Bold,
            FontFace::Display,
            Align::Center,
            theme.text,
        );
        border(
            renderer,
            portrait,
            portrait.w * 0.5,
            if theme.dark {
                Color::WHITE.with_alpha(0.10)
            } else {
                Color::BLACK.with_alpha(0.08)
            },
        );
    }

    let matching: Vec<_> = model
        .library
        .tracks
        .iter()
        .filter(|row| {
            row.track
                .artists
                .iter()
                .any(|value| value.eq_ignore_ascii_case(artist))
        })
        .collect();
    let album_keys: std::collections::BTreeSet<_> = matching
        .iter()
        .map(|row| row.track.album_key.as_str())
        .filter(|key| !key.is_empty())
        .collect();
    let summary = if matching.is_empty() {
        "Sin coincidencias en tu biblioteca".to_owned()
    } else {
        let albums = if album_keys.len() == 1 {
            "1 álbum".to_owned()
        } else {
            format!("{} álbumes", album_keys.len())
        };
        let songs = if matching.len() == 1 {
            "1 canción en tu biblioteca".to_owned()
        } else {
            format!("{} canciones en tu biblioteca", matching.len())
        };
        format!("{albums}   {songs}")
    };
    let mut genres: Vec<String> = matching
        .iter()
        .flat_map(|row| row.track.genres.iter().cloned())
        .collect();
    genres.sort();
    genres.dedup();

    let name_y = if tall {
        portrait.bottom() + 12.0
    } else {
        top + if face >= 120.0 { 23.0 } else { 16.0 }
    };
    let name_size = if compact { 25.0 } else { 35.0 };
    let name_h = name_size * 1.24;
    text_face(
        renderer,
        &fit_text(artist, name_size, identity_w),
        Rect {
            x: identity_x,
            y: name_y,
            w: identity_w,
            h: name_h,
        },
        name_size,
        Weight::Bold,
        FontFace::Display,
        Align::Left,
        theme.text,
    );
    let meta_w = if tall { profile.w } else { identity_w };
    let meta_x = if tall { profile.x } else { identity_x };
    let summary_y = name_y + name_h + if compact { 5.0 } else { 9.0 };
    text(
        renderer,
        &fit_text(&summary, 14.0, meta_w),
        Rect {
            x: meta_x,
            y: summary_y,
            w: meta_w,
            h: 20.0,
        },
        14.0,
        Weight::Normal,
        Align::Left,
        secondary_ink(theme),
    );
    if !genres.is_empty() {
        text(
            renderer,
            &fit_text(&genres.join(" · "), 12.5, meta_w),
            Rect {
                x: meta_x,
                y: summary_y + 23.0,
                w: meta_w,
                h: 18.0,
            },
            12.5,
            Weight::Normal,
            Align::Left,
            detail_ink(theme),
        );
    }
    let content_top = if tall {
        summary_y + if genres.is_empty() { 36.0 } else { 57.0 }
    } else {
        top + face + 24.0
    };
    let albums: std::collections::BTreeSet<_> = matching
        .iter()
        .filter(|row| !row.track.album_key.is_empty())
        .map(|row| row.track.album_title.trim())
        .filter(|title| !title.is_empty())
        .collect();
    if !albums.is_empty() && content_top + 58.0 <= profile.bottom() {
        renderer.draw_rect(
            profile.x,
            content_top,
            profile.w,
            1.0,
            0.0,
            theme.glass_border,
        );
        let heading = if albums.len() == 1 {
            "1 álbum en tu biblioteca".to_owned()
        } else {
            format!("{} álbumes en tu biblioteca", albums.len())
        };
        text(
            renderer,
            &heading,
            Rect {
                x: profile.x,
                y: content_top + 16.0,
                w: profile.w,
                h: 26.0,
            },
            15.0,
            Weight::SemiBold,
            Align::Left,
            theme.text,
        );
        let names = albums
            .into_iter()
            .take(2)
            .collect::<Vec<_>>()
            .join("   ·   ");
        text(
            renderer,
            &fit_text(&names, 13.0, profile.w),
            Rect {
                x: profile.x,
                y: content_top + 44.0,
                w: profile.w,
                h: 20.0,
            },
            13.0,
            Weight::Normal,
            Align::Left,
            secondary_ink(theme),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ShellLayout;

    #[test]
    fn geometry_uses_two_bounded_columns_at_1280_by_800() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let geometry = geometry(layout);
        assert!((geometry.hero.w - 536.0).abs() < 2.0, "{}", geometry.hero.w);
        assert!((geometry.pane.w - 557.0).abs() < 2.0, "{}", geometry.pane.w);
        assert!(
            (geometry.cover.w - 376.0).abs() <= 1.0,
            "{}",
            geometry.cover.w
        );
        assert!(geometry.hero.x >= 50.9 && geometry.hero.x <= 51.3);
        assert!(geometry.hero.right() < geometry.pane.x);
        assert!(geometry.tabs.right() <= geometry.pane.right());
        assert!(geometry.lyrics.bottom() <= geometry.pane.bottom());
        assert!(geometry.play.y + geometry.play.h <= geometry.pane.bottom());
        assert!(geometry.volume_slider.right() <= geometry.meta.right());
        assert!(
            (geometry.cover.y - 91.0).abs() <= 1.0,
            "{}",
            geometry.cover.y
        );
        let play_center = geometry.play.y + geometry.play.h * 0.5;
        assert!((play_center - 628.0).abs() <= 1.0, "{play_center}");
    }

    #[test]
    fn geometry_fits_minimum_supported_window() {
        let layout = ShellLayout::compute(960.0, 620.0, false, true);
        let geometry = geometry(layout);
        assert!(geometry.cover.w >= 128.0);
        assert!(geometry.cover.w <= 238.0);
        assert!(geometry.hero.right() < geometry.pane.x);
        assert!(geometry.play.bottom() <= layout.height);
        assert!(geometry.lyrics.h > 100.0);
    }

    #[test]
    fn active_lyric_uses_last_line_not_after_position() {
        let lines: Vec<_> = (0..8)
            .map(|index| ciacco_core::models::LyricsLine {
                time_ms: (index + 1) * 1000,
                text: format!("Verso {}", index + 1),
                words: Vec::new(),
            })
            .collect();
        let mut ui = crate::state::UiState::default();
        ui.open_now_playing();
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let library = crate::state::LibraryData::default();
        let player = ciacco_core::contracts::PlayerSnapshot::default();
        let queue = Vec::new();
        let settings = ciacco_core::models::AppSettings::default();
        let theme = crate::theme::Theme::dark();
        let scroll = crate::views::ScrollState::default();
        for (position, expected) in [(3500, Some(2)), (8500, Some(7)), (500, None)] {
            let progress = ciacco_core::models::PlaybackProgress {
                is_playing: true,
                is_paused: false,
                track_id: Some(1),
                position_ms: position,
                duration_ms: 60_000,
                level: 0.0,
                level_low: 0.0,
                level_mid: 0.0,
                level_high: 0.0,
                stereo_pan: 0.0,
                kick_impulse: 0.0,
                meters: ciacco_core::models::AudioMeters::default(),
            };
            let model = ViewModel {
                palettes: None,
                theme: &theme,
                layout,
                ui: &ui,
                library: &library,
                plugins: &[],
                player: &player,
                queue: &queue,
                progress: &progress,
                settings: &settings,
                loading: false,
                scroll: &scroll,
                hover: None,
                now_tab: 0,
                now_quiet: 0.0,
                current_disliked: false,
                lyrics: &lines,
                lyrics_resolution: None,
                current_cover_path: None,
                effect: None,
                single_click_play: true,
                dpr: 1.0,
                managed_playlist: None,
                local_align_status: None,
                bundled_plugins: &[],
                plugin_catalogue: &[],
            };
            assert_eq!(active_lyric_index(&model), expected);
        }
    }

    fn reveal_at(
        lines: &[ciacco_core::models::LyricsLine],
        position_ms: u64,
    ) -> Option<ActiveWordReveal> {
        reveal_with_heuristic(lines, position_ms, true)
    }

    fn reveal_with_heuristic(
        lines: &[ciacco_core::models::LyricsLine],
        position_ms: u64,
        karaoke_heuristic: bool,
    ) -> Option<ActiveWordReveal> {
        use ciacco_core::integrations::lyrics::{
            LyricsIntent, LyricsResolution, LyricsTrackIdentity,
        };
        let ui = crate::state::UiState::default();
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let library = crate::state::LibraryData::default();
        let player = ciacco_core::contracts::PlayerSnapshot::default();
        let queue = Vec::new();
        let settings = ciacco_core::models::AppSettings {
            karaoke_heuristic,
            ..ciacco_core::models::AppSettings::default()
        };
        let theme = crate::theme::Theme::dark();
        let scroll = crate::views::ScrollState::default();
        let progress = ciacco_core::models::PlaybackProgress {
            is_playing: true,
            is_paused: false,
            track_id: Some(1),
            position_ms,
            duration_ms: 60_000,
            level: 0.0,
            level_low: 0.0,
            level_mid: 0.0,
            level_high: 0.0,
            stereo_pan: 0.0,
            kick_impulse: 0.0,
            meters: ciacco_core::models::AudioMeters::default(),
        };
        let identity = LyricsTrackIdentity {
            track_id: 1,
            path: "C:/Music/test.flac".into(),
            title: "Test".into(),
            artist: "Artista".into(),
            album: "Álbum".into(),
            duration_ms: Some(60_000),
        };
        let resolution = LyricsResolution::Loading {
            identity,
            intent: LyricsIntent::Playback,
        };
        let model = lyrics_view(
            &theme,
            layout,
            &ui,
            &library,
            &player,
            &queue,
            &progress,
            &settings,
            &scroll,
            lines,
            &resolution,
        );
        active_word_reveal(&model, 0)
    }

    #[test]
    fn active_line_reveals_letters_progressively_with_line_timing() {
        let lines = vec![
            ciacco_core::models::LyricsLine {
                time_ms: 1000,
                text: "uno dos tres".into(),
                words: Vec::new(),
            },
            ciacco_core::models::LyricsLine {
                time_ms: 7000,
                text: "siguiente".into(),
                words: Vec::new(),
            },
        ];
        let start = reveal_at(&lines, 1000).expect("reveal");
        assert_eq!(start.word, 0);
        assert!(start.progress < 0.01);
        let quarter = reveal_at(&lines, 2500).expect("reveal");
        assert_eq!(quarter.word, 0);
        assert!((quarter.progress - 0.8333).abs() < 0.01, "{quarter:?}");
        let middle = reveal_at(&lines, 4000).expect("reveal");
        assert_eq!(middle.word, 1);
        assert!((middle.progress - 0.6667).abs() < 0.01, "{middle:?}");
        let end = reveal_at(&lines, 6900).expect("reveal");
        assert_eq!(end.word, 2);
        assert!(end.progress > 0.95);
    }

    #[test]
    fn single_word_lines_also_advance_letter_by_letter() {
        let lines = vec![ciacco_core::models::LyricsLine {
            time_ms: 1000,
            text: "cuatro".into(),
            words: Vec::new(),
        }];
        let early = reveal_at(&lines, 1750).expect("reveal");
        assert_eq!(early.word, 0);
        assert!((early.progress - 0.25).abs() < 0.01, "{early:?}");
        let late = reveal_at(&lines, 3250).expect("reveal");
        assert!((late.progress - 0.75).abs() < 0.01, "{late:?}");
    }

    #[test]
    fn authored_word_spans_drive_the_letter_reveal() {
        use ciacco_core::models::LyricWord;
        let lines = vec![ciacco_core::models::LyricsLine {
            time_ms: 1000,
            text: "hola mundo".into(),
            words: vec![
                LyricWord {
                    time_ms: 1000,
                    end_ms: None,
                    end_inferred: false,
                    text: "hola".into(),
                    synthetic: false,
                },
                LyricWord {
                    time_ms: 1400,
                    end_ms: Some(2200),
                    end_inferred: false,
                    text: "mundo".into(),
                    synthetic: false,
                },
            ],
        }];
        let started = reveal_at(&lines, 1100).expect("reveal");
        assert_eq!(started.word, 0);
        assert!((started.progress - 0.25).abs() < 0.01, "{started:?}");
        let second = reveal_at(&lines, 1800).expect("reveal");
        assert_eq!(second.word, 1);
        assert!((second.progress - 0.5).abs() < 0.01, "{second:?}");
    }

    #[test]
    fn segmented_a2_and_cjk_word_timings_survive_token_mismatch() {
        use ciacco_core::models::{LyricWord, LyricsLine};
        let a2 = vec![LyricsLine {
            time_ms: 1000,
            text: "Hola mundo".into(),
            words: vec![
                LyricWord {
                    time_ms: 1000,
                    end_ms: None,
                    end_inferred: false,
                    text: "Ho".into(),
                    synthetic: false,
                },
                LyricWord {
                    time_ms: 1300,
                    end_ms: None,
                    end_inferred: false,
                    text: "la".into(),
                    synthetic: false,
                },
                LyricWord {
                    time_ms: 1800,
                    end_ms: Some(2200),
                    end_inferred: false,
                    text: "mundo".into(),
                    synthetic: false,
                },
            ],
        }];
        let ho = reveal_at(&a2, 1150).expect("tramo Ho");
        assert_eq!(ho.word, 0);
        assert!((ho.progress - 0.5).abs() < 0.01, "{ho:?}");
        assert!((ho.cut - 1.0).abs() < 0.01, "{ho:?}");
        let la = reveal_at(&a2, 1550).expect("tramo la");
        assert_eq!(la.word, 1);
        assert!((la.progress - 0.5).abs() < 0.01, "{la:?}");
        assert!((la.cut - 3.0).abs() < 0.01, "{la:?}");
        let mundo = reveal_at(&a2, 2000).expect("palabra mundo");
        assert_eq!(mundo.word, 2);
        assert!((mundo.progress - 0.5).abs() < 0.01, "{mundo:?}");
        assert!((mundo.cut - 6.5).abs() < 0.01, "{mundo:?}");

        let cjk = vec![LyricsLine {
            time_ms: 1000,
            text: "你好世界".into(),
            words: ["你", "好", "世", "界"]
                .iter()
                .enumerate()
                .map(|(index, text)| LyricWord {
                    time_ms: 1000 + index as u64 * 500,
                    end_ms: None,
                    end_inferred: false,
                    text: (*text).into(),
                    synthetic: false,
                })
                .collect(),
        }];
        let hao = reveal_at(&cjk, 1750).expect("tramo 好");
        assert_eq!(hao.word, 1);
        assert!((hao.progress - 0.5).abs() < 0.01, "{hao:?}");
        assert!((hao.cut - 1.5).abs() < 0.01, "{hao:?}");
        assert_eq!(
            row_reveal("你好世界", 0, hao.cut),
            RowReveal::Partial {
                byte: "你".len(),
                fraction: 0.5,
            }
        );
    }

    #[test]
    fn karaoke_heuristic_gates_synthetic_and_keeps_real_timings() {
        use ciacco_core::models::{LyricWord, LyricsLine};
        let without_words = vec![LyricsLine {
            time_ms: 1000,
            text: "uno dos tres".into(),
            words: Vec::new(),
        }];
        assert!(reveal_with_heuristic(&without_words, 2500, true).is_some());
        assert!(reveal_with_heuristic(&without_words, 2500, false).is_none());

        let synthetic = vec![LyricsLine {
            time_ms: 1000,
            text: "uno dos".into(),
            words: vec![
                LyricWord {
                    time_ms: 1000,
                    end_ms: Some(1600),
                    end_inferred: true,
                    text: "uno".into(),
                    synthetic: true,
                },
                LyricWord {
                    time_ms: 1600,
                    end_ms: Some(2200),
                    end_inferred: true,
                    text: "dos".into(),
                    synthetic: true,
                },
            ],
        }];
        let visible = reveal_with_heuristic(&synthetic, 1900, true).expect("heurística activa");
        assert_eq!(visible.word, 1);
        assert!((visible.progress - 0.5).abs() < 0.01, "{visible:?}");
        assert!(reveal_with_heuristic(&synthetic, 1900, false).is_none());

        let mut mixed = synthetic.clone();
        mixed[0].words[0].synthetic = false;
        let mixed_reveal = reveal_with_heuristic(&mixed, 1900, false).expect("palabra real mixta");
        assert_eq!(mixed_reveal.word, 1);
        assert!(
            (mixed_reveal.progress - 0.5).abs() < 0.01,
            "{mixed_reveal:?}"
        );

        let real = vec![LyricsLine {
            time_ms: 1000,
            text: "hola mundo".into(),
            words: vec![
                LyricWord {
                    time_ms: 1000,
                    end_ms: None,
                    end_inferred: false,
                    text: "hola".into(),
                    synthetic: false,
                },
                LyricWord {
                    time_ms: 1400,
                    end_ms: Some(2200),
                    end_inferred: false,
                    text: "mundo".into(),
                    synthetic: false,
                },
            ],
        }];
        assert!(reveal_with_heuristic(&real, 1800, false).is_some());
    }

    #[test]
    fn word_reveal_interpolates_letters_inside_each_word_window() {
        use ciacco_core::models::{LyricWord, LyricsLine};
        let lines = vec![LyricsLine {
            time_ms: 1000,
            text: "sol mundo".into(),
            words: vec![
                LyricWord {
                    time_ms: 1000,
                    end_ms: Some(1400),
                    end_inferred: false,
                    text: "sol".into(),
                    synthetic: false,
                },
                LyricWord {
                    time_ms: 2000,
                    end_ms: Some(2400),
                    end_inferred: false,
                    text: "mundo".into(),
                    synthetic: false,
                },
            ],
        }];
        let half = reveal_at(&lines, 1200).expect("mitad de sol");
        assert_eq!(half.word, 0);
        assert!((half.progress - 0.5).abs() < 0.01, "{half:?}");
        assert!((half.cut - 1.5).abs() < 0.01, "{half:?}");
        assert_eq!(
            row_reveal("sol mundo", 0, half.cut),
            RowReveal::Partial {
                byte: 1,
                fraction: 0.5,
            }
        );
        let between = reveal_at(&lines, 1700).expect("pausa entre palabras");
        assert_eq!(between.word, 0);
        assert!((between.progress - 1.0).abs() < 0.01, "{between:?}");
        assert!((between.cut - 3.0).abs() < 0.01, "{between:?}");
        assert_eq!(
            row_reveal("sol mundo", 0, between.cut),
            RowReveal::Partial {
                byte: 4,
                fraction: 0.0,
            }
        );
        let mundo = reveal_at(&lines, 2200).expect("mitad de mundo");
        assert_eq!(mundo.word, 1);
        assert!((mundo.progress - 0.5).abs() < 0.01, "{mundo:?}");
        assert!((mundo.cut - 5.5).abs() < 0.01, "{mundo:?}");
        assert_eq!(
            row_reveal("sol mundo", 0, mundo.cut),
            RowReveal::Partial {
                byte: 6,
                fraction: 0.5,
            }
        );
        let rows = ["sol", "mundo"];
        assert_eq!(
            row_reveal(rows[0], 0, half.cut),
            RowReveal::Partial {
                byte: 1,
                fraction: 0.5,
            }
        );
        assert_eq!(row_reveal(rows[1], 3, half.cut), RowReveal::None);
        assert_eq!(row_reveal(rows[0], 0, 4.5), RowReveal::Full);
        assert_eq!(
            row_reveal(rows[1], 3, 4.5),
            RowReveal::Partial {
                byte: 1,
                fraction: 0.5,
            }
        );
    }

    #[test]
    fn reveal_handles_empty_and_mismatched_words_without_panicking() {
        use ciacco_core::models::{LyricWord, LyricsLine};
        let empty = vec![LyricsLine {
            time_ms: 1000,
            text: "   ".into(),
            words: Vec::new(),
        }];
        assert!(reveal_at(&empty, 1500).is_none());
        let empty_word = vec![LyricsLine {
            time_ms: 1000,
            text: "hola".into(),
            words: vec![LyricWord {
                time_ms: 1000,
                end_ms: None,
                end_inferred: false,
                text: "   ".into(),
                synthetic: false,
            }],
        }];
        assert!(reveal_with_heuristic(&empty_word, 1500, false).is_none());
        assert!(reveal_with_heuristic(&empty_word, 1500, true).is_some());
        let mismatched = vec![LyricsLine {
            time_ms: 1000,
            text: "hola".into(),
            words: vec![LyricWord {
                time_ms: 1000,
                end_ms: Some(900),
                end_inferred: false,
                text: "palabra larga".into(),
                synthetic: false,
            }],
        }];
        assert!(reveal_with_heuristic(&mismatched, 1500, false).is_none());
        assert!(reveal_with_heuristic(&mismatched, 1500, true).is_some());
        let empty_text_with_words = vec![LyricsLine {
            time_ms: 1000,
            text: String::new(),
            words: vec![LyricWord {
                time_ms: 1000,
                end_ms: None,
                end_inferred: false,
                text: "x".into(),
                synthetic: false,
            }],
        }];
        assert!(reveal_at(&empty_text_with_words, 1500).is_none());
        assert_eq!(row_reveal("", 0, 0.5), RowReveal::None);
        assert_eq!(row_reveal("   ", 0, 0.5), RowReveal::None);
        assert_eq!(row_reveal("hola", 0, f32::NAN), RowReveal::None);
    }

    #[test]
    fn reveal_keeps_combining_and_zwj_clusters_whole() {
        use ciacco_core::models::{LyricWord, LyricsLine};

        let family = "👩‍👩‍👧‍👦";
        let text = format!("e\u{301} {family}");
        let family_start = text.find(family).expect("inicio de la familia");
        let lines = vec![LyricsLine {
            time_ms: 1000,
            text: text.clone(),
            words: vec![
                LyricWord {
                    time_ms: 1000,
                    end_ms: Some(1400),
                    end_inferred: false,
                    text: "e\u{301}".into(),
                    synthetic: false,
                },
                LyricWord {
                    time_ms: 2000,
                    end_ms: Some(2400),
                    end_inferred: false,
                    text: family.into(),
                    synthetic: false,
                },
            ],
        }];

        let combined = reveal_at(&lines, 1200).expect("mitad de e combinada");
        assert_eq!(combined.word, 0);
        assert!((combined.progress - 0.5).abs() < 0.01, "{combined:?}");
        assert!((combined.cut - 0.5).abs() < 0.01, "{combined:?}");
        assert_eq!(
            row_reveal(&text, 0, combined.cut),
            RowReveal::Partial {
                byte: 0,
                fraction: 0.5,
            }
        );
        assert_eq!(lyric_cluster_end(&text, 0), "e\u{301}".len());
        assert_eq!(row_reveal("e\u{301}", 0, 1.0), RowReveal::Full);

        let family_mid = reveal_at(&lines, 2200).expect("mitad de la familia");
        assert_eq!(family_mid.word, 1);
        assert!((family_mid.cut - 1.5).abs() < 0.01, "{family_mid:?}");
        let RowReveal::Partial { byte, fraction } = row_reveal(&text, 0, family_mid.cut) else {
            panic!("se esperaba revelado parcial de la familia");
        };
        assert_eq!(byte, family_start);
        assert!((fraction - 0.5).abs() < 0.01);
        assert_eq!(lyric_cluster_end(&text, byte), text.len());

        let cluster_starts: Vec<usize> = lyric_clusters(&text).map(|(byte, _)| byte).collect();
        for step in 0..=20 {
            if let RowReveal::Partial { byte, .. } = row_reveal(&text, 0, step as f32 * 0.1) {
                assert!(
                    cluster_starts.contains(&byte),
                    "corte {step} en byte {byte}, no en límite de clúster"
                );
                assert!(text.is_char_boundary(byte));
            }
        }

        let synthetic_lines = vec![
            LyricsLine {
                time_ms: 1000,
                text: text.clone(),
                words: Vec::new(),
            },
            LyricsLine {
                time_ms: 5000,
                text: "fin".into(),
                words: Vec::new(),
            },
        ];
        let synthetic_early =
            reveal_at(&synthetic_lines, 2000).expect("mitad de e combinada sintética");
        assert_eq!(synthetic_early.word, 0);
        assert!(
            (synthetic_early.cut - 0.5).abs() < 0.01,
            "{synthetic_early:?}"
        );
        assert_eq!(
            row_reveal(&text, 0, synthetic_early.cut),
            RowReveal::Partial {
                byte: 0,
                fraction: 0.5,
            }
        );
        let synthetic_family =
            reveal_at(&synthetic_lines, 3000).expect("inicio de la familia sintética");
        assert_eq!(synthetic_family.word, 1);
        assert_eq!(
            row_reveal(&text, 0, synthetic_family.cut),
            RowReveal::Partial {
                byte: family_start,
                fraction: 0.0,
            }
        );
    }

    #[test]
    fn lyrics_source_labels_prioritize_generation_and_distinguish_storage() {
        let generated = LyricsResult {
            source: LyricsSource::Lrc,
            created_lyrics: true,
            ..Default::default()
        };
        assert_eq!(lyrics_source_label(&generated), "Fuente: letra generada");
        let generated_plugin = LyricsResult {
            source: LyricsSource::Plugin,
            created_lyrics: true,
            ..Default::default()
        };
        assert_eq!(
            lyrics_source_label(&generated_plugin),
            "Fuente: letra generada"
        );

        let saved_lrc = LyricsResult {
            source: LyricsSource::Lrc,
            saved_lrc_path: Some("song.lrc".into()),
            ..Default::default()
        };
        assert_eq!(
            lyrics_source_label(&saved_lrc),
            "Fuente: archivo .lrc local"
        );
        let stored_lrc = LyricsResult {
            source: LyricsSource::Lrc,
            ..Default::default()
        };
        assert_eq!(lyrics_source_label(&stored_lrc), "Fuente: LRC guardado");
        let lrclib = LyricsResult {
            source: LyricsSource::Lrclib,
            ..Default::default()
        };
        assert_eq!(lyrics_source_label(&lrclib), "Fuente: LRCLIB");
        let plugin = LyricsResult {
            source: LyricsSource::Plugin,
            ..Default::default()
        };
        assert_eq!(lyrics_source_label(&plugin), "Fuente: proveedor");
        let embedded = LyricsResult {
            source: LyricsSource::Embedded,
            ..Default::default()
        };
        assert_eq!(
            lyrics_source_label(&embedded),
            "Fuente: etiqueta incrustada"
        );
    }

    #[test]
    fn long_lyric_wraps_without_losing_words() {
        let text =
            "Una línea muchísimo más larga que necesita dos renglones en una ventana compacta";
        let lines = wrap_lyric(text, 300.0, 24.0, LYRICS_TRACKING);
        assert!(lines.len() >= 2, "{lines:?}");
        assert_eq!(lines.join(" "), text);
        assert!(lines.iter().all(|line| !line.is_empty()));
    }

    #[test]
    fn tracked_long_lyric_keeps_three_lines_at_compact_width() {
        let text = "Verso seis de madrugada, la ciudad respira lento y nos encuentra en otra parte";
        let lines = wrap_lyric(text, 369.5, 24.0, LYRICS_TRACKING);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines.join(" "), text);
        assert!(lines
            .iter()
            .all(|line| lyric_text_width(line, 24.0, LYRICS_TRACKING) <= 369.5 + 0.01));
    }

    #[test]
    fn lyric_rows_use_the_wrapped_line_box_and_match_reference_pitch() {
        let wide = lyric_line_height(29.0);
        let compact = lyric_line_height(24.0);
        assert!((wide - 39.15).abs() < 0.001, "{wide}");
        assert!((compact - 32.4).abs() < 0.001, "{compact}");
        let pitch_wide = wide + 8.0 + 16.0;
        let pitch_compact = compact + 8.0 + 16.0;
        // Physical 125 % rows: 39.15 + 8 + 16 = 63.15 DIP = 78.94 px.
        assert!((pitch_wide * 1.25 - 78.94).abs() < 0.05, "{pitch_wide}");
        assert!(
            (pitch_compact * 1.25 - 70.5).abs() < 0.05,
            "{pitch_compact}"
        );
        // DirectWrite starts the focused ink slightly lower than Qt's box.
        assert!((LYRICS_DRAW_OFFSET - 4.6).abs() < 0.001);
    }

    #[test]
    fn metadata_rows_clear_the_reaction_capsule_and_stay_inside_meta() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let geometry = geometry(layout);
        let artist_y = geometry.meta.y + ARTIST_ROW_OFFSET;
        let album_y = geometry.meta.y + ALBUM_ROW_OFFSET;
        assert!(artist_y >= geometry.meta.y + REACTION_HEIGHT + 5.0);
        assert!(album_y - artist_y >= 24.0);
        assert!(album_y + 18.0 <= geometry.meta.bottom() + 0.01);
        assert!((album_y - artist_y - 25.2).abs() < 0.001);
    }

    #[test]
    fn lyric_layer_revision_tracks_active_verse_and_text_only() {
        let mut lines: Vec<_> = (0..8)
            .map(|index| ciacco_core::models::LyricsLine {
                time_ms: (index + 1) * 1000,
                text: format!("Verso {}", index + 1),
                words: Vec::new(),
            })
            .collect();
        let mut ui = crate::state::UiState::default();
        ui.open_now_playing();
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let area = geometry(layout).lyrics;
        let library = crate::state::LibraryData::default();
        let player = ciacco_core::contracts::PlayerSnapshot::default();
        let queue = Vec::new();
        let settings = ciacco_core::models::AppSettings::default();
        let theme = crate::theme::Theme::dark();
        let scroll = crate::views::ScrollState::default();
        let key_at = |position_ms: u64, lines: &[ciacco_core::models::LyricsLine]| -> (u64, u64) {
            let progress = ciacco_core::models::PlaybackProgress {
                is_playing: true,
                is_paused: false,
                track_id: Some(1),
                position_ms,
                duration_ms: 60_000,
                level: 0.0,
                level_low: 0.0,
                level_mid: 0.0,
                level_high: 0.0,
                stereo_pan: 0.0,
                kick_impulse: 0.0,
                meters: ciacco_core::models::AudioMeters::default(),
            };
            let model = ViewModel {
                palettes: None,
                theme: &theme,
                layout,
                ui: &ui,
                library: &library,
                plugins: &[],
                player: &player,
                queue: &queue,
                progress: &progress,
                settings: &settings,
                loading: false,
                scroll: &scroll,
                hover: None,
                now_tab: 0,
                now_quiet: 0.0,
                current_disliked: false,
                lyrics: lines,
                lyrics_resolution: None,
                current_cover_path: None,
                effect: None,
                single_click_play: true,
                dpr: 1.0,
                managed_playlist: None,
                local_align_status: None,
                bundled_plugins: &[],
                plugin_catalogue: &[],
            };
            let layer_key = lyrics_layer_key(&model, area);
            let block = LyricBlock {
                index: 1,
                lines: vec!["Verso 2".into()],
                is_active: false,
                top: 120.0,
                height: 40.0,
            };
            let blur_key = lyric_blur_layer_key(&model, area, &block, 0.5, 5.0);
            assert_eq!(
                blur_key,
                lyric_blur_layer_key(&model, area, &block, 0.5, 5.0)
            );
            let shifted = LyricBlock {
                index: block.index,
                lines: vec!["Verso 2".into()],
                is_active: false,
                top: block.top + 1.0,
                height: block.height,
            };
            assert_ne!(
                blur_key,
                lyric_blur_layer_key(&model, area, &shifted, 0.5, 5.0)
            );
            assert_ne!(
                blur_key,
                lyric_blur_layer_key(&model, area, &block, 0.6, 5.0)
            );
            assert_ne!(
                blur_key,
                lyric_blur_layer_key(&model, area, &block, 0.5, 6.0)
            );
            (layer_key, blur_key)
        };
        // Time moving inside one verse reuses the layer; crossing the next
        // timestamp or editing a line invalidates it.
        let first = key_at(1_400, &lines);
        assert_eq!(first, key_at(1_900, &lines));
        let second = key_at(2_600, &lines);
        assert_ne!(first, second);
        assert_eq!(second, key_at(2_900, &lines));
        lines[4].text = "Texto nuevo".into();
        assert_ne!(second, key_at(2_600, &lines));
    }

    #[test]
    fn lyric_lens_spreads_and_softens_distant_verses() {
        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let area = geometry(layout).lyrics;
        let focus_band = (area.h * 0.34).floor();
        let aperture = area.y + focus_band + 14.0;
        let centers = [
            aperture - 180.0,
            aperture - 110.0,
            aperture - 55.0,
            aperture,
            aperture + 55.0,
            aperture + 120.0,
            aperture + 220.0,
        ];
        let lens: Vec<f32> = centers
            .into_iter()
            .map(|center| lyric_lens_distance(center, area, focus_band))
            .collect();
        assert!(lens[..=3].windows(2).all(|pair| pair[0] > pair[1]));
        assert!(lens[3..].windows(2).all(|pair| pair[0] < pair[1]));
        let emphasis: Vec<f32> = lens.iter().map(|value| lyric_emphasis(*value)).collect();
        assert!(emphasis[..=3].windows(2).all(|pair| pair[0] < pair[1]));
        assert!(emphasis[3..].windows(2).all(|pair| pair[0] > pair[1]));
        assert!(emphasis.iter().all(|value| (0.37..=0.64).contains(value)));
        let blur: Vec<f32> = lens.iter().map(|value| lyric_blur_radius(*value)).collect();
        assert!(blur[..=3].windows(2).all(|pair| pair[0] >= pair[1]));
        assert!(blur[3..].windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(lyric_blur_radius(1.0) > 8.7);
        assert_eq!(lyric_stage_mask(area.y, area), 0.0);
        assert_eq!(lyric_stage_mask(area.bottom(), area), 0.0);
        assert_eq!(lyric_stage_mask(area.y + area.h * 0.5, area), 1.0);
    }

    #[test]
    fn local_reactions_follow_measured_title_and_form_one_capsule() {
        let meta = Rect {
            x: 131.0,
            y: 493.0,
            w: 376.0,
            h: 89.0,
        };
        let (capsule, heart, dislike) = reaction_geometry(meta, 117.0);
        assert!((capsule.x - 262.0).abs() < 0.001);
        assert!((capsule.y - meta.y).abs() < 0.001);
        assert!((capsule.w - 80.0).abs() < 0.001);
        assert!((capsule.h - 40.0).abs() < 0.001);
        assert!((heart.x - capsule.x - 4.0).abs() < 0.001);
        assert!((dislike.right() - capsule.right() + 4.0).abs() < 0.001);
        assert!((heart.y + heart.h * 0.5 - capsule.y - capsule.h * 0.5).abs() < 0.001);
        assert!((heart.w - 36.0).abs() < 0.001);
        // Long titles cannot push the capsule outside the metadata column.
        let (clamped, _, _) = reaction_geometry(meta, 900.0);
        assert!((clamped.right() - meta.right()).abs() < 0.001);
        // The same real-time estimate used by hit testing stays within the
        // Segoe UI advance of the synthetic title (DirectWrite measured
        // 115-117 logical px before QML's negative tracking).
        let estimate = estimated_title_width("Pista 001");
        assert!((estimate - 117.0).abs() < 7.0, "{estimate}");
    }

    #[test]
    fn gaussian_blur_keeps_former_sigma_and_pads_its_tail() {
        let sigma = lyric_blur_sigma(5.6);
        assert!((sigma - 2.62836).abs() < 0.001, "{sigma}");
        let padding = lyric_blur_padding(sigma);
        assert!(padding >= sigma * 3.0);
        assert_eq!(lyric_blur_sigma(0.0), 0.0);
        assert_eq!(lyric_blur_padding(0.0), 1.0);
    }

    #[test]
    fn blurred_lyric_bounds_cover_every_wrapped_row_and_padding() {
        let area = Rect {
            x: 500.0,
            y: 100.0,
            w: 400.0,
            h: 400.0,
        };
        let block = LyricBlock {
            index: 2,
            lines: vec!["uno".into(), "dos".into(), "tres".into()],
            is_active: false,
            top: 160.0,
            height: 80.0,
        };
        let line_height = 30.0;
        let padding = 12.0;
        let bounds = lyric_blur_bounds(area, &block, line_height, padding);
        let first_top = block.top + LYRICS_DRAW_OFFSET;
        let last_bottom = first_top + 2.0 * line_height + line_height * 1.12;
        assert!((bounds.y - (first_top - padding)).abs() < 0.001);
        assert!(bounds.bottom() >= last_bottom + padding - 0.001);
        assert_eq!(bounds.x, area.x);
        assert_eq!(bounds.w, area.w);
        assert_eq!(
            lyric_blur_slot(LYRIC_BLUR_SLOTS.len() - 1),
            Some(LYRIC_BLUR_SLOTS[LYRIC_BLUR_SLOTS.len() - 1])
        );
        assert!(lyric_blur_slot(LYRIC_BLUR_SLOTS.len()).is_none());
    }

    #[allow(clippy::too_many_arguments)]
    fn lyrics_view<'a>(
        theme: &'a crate::theme::Theme,
        layout: ShellLayout,
        ui: &'a crate::state::UiState,
        library: &'a crate::state::LibraryData,
        player: &'a ciacco_core::contracts::PlayerSnapshot,
        queue: &'a [ciacco_core::contracts::QueueItem],
        progress: &'a ciacco_core::models::PlaybackProgress,
        settings: &'a ciacco_core::models::AppSettings,
        scroll: &'a crate::views::ScrollState,
        lines: &'a [ciacco_core::models::LyricsLine],
        resolution: &'a ciacco_core::integrations::lyrics::LyricsResolution,
    ) -> ViewModel<'a> {
        ViewModel {
            palettes: None,
            theme,
            layout,
            ui,
            library,
            plugins: &[],
            player,
            queue,
            progress,
            settings,
            loading: false,
            scroll,
            hover: None,
            now_tab: 0,
            now_quiet: 0.0,
            current_disliked: false,
            lyrics: lines,
            lyrics_resolution: Some(resolution),
            current_cover_path: None,
            effect: None,
            single_click_play: true,
            dpr: 1.0,
            managed_playlist: None,
            local_align_status: None,
            bundled_plugins: &[],
            plugin_catalogue: &[],
        }
    }

    #[test]
    fn lyrics_states_expose_retry_and_preserved_result() {
        use ciacco_core::integrations::lyrics::{
            LyricsIntent, LyricsResolution, LyricsRestriction, LyricsTrackIdentity,
        };

        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let now = geometry(layout);
        let theme = crate::theme::Theme::dark();
        let mut ui = crate::state::UiState::default();
        ui.open_now_playing();
        let library = crate::state::LibraryData::default();
        let player = ciacco_core::contracts::PlayerSnapshot {
            track_id: Some(7),
            ..Default::default()
        };
        let queue = Vec::new();
        let progress = ciacco_core::models::PlaybackProgress {
            is_playing: true,
            is_paused: false,
            track_id: Some(7),
            position_ms: 1_500,
            duration_ms: 60_000,
            level: 0.0,
            level_low: 0.0,
            level_mid: 0.0,
            level_high: 0.0,
            stereo_pan: 0.0,
            kick_impulse: 0.0,
            meters: ciacco_core::models::AudioMeters::default(),
        };
        let settings = ciacco_core::models::AppSettings::default();
        let scroll = crate::views::ScrollState::default();
        let identity = LyricsTrackIdentity::from_track(&ciacco_core::models::Track {
            id: 7,
            path: r"C:\Music\song.flac".into(),
            title: "Canción".into(),
            artists: vec!["Artista".into()],
            duration_ms: 60_000,
            ..Default::default()
        });

        let empty = LyricsResolution::Empty {
            identity: identity.clone(),
            intent: LyricsIntent::Playback,
        };
        let model = lyrics_view(
            &theme,
            layout,
            &ui,
            &library,
            &player,
            &queue,
            &progress,
            &settings,
            &scroll,
            &[],
            &empty,
        );
        assert!(lyrics_review_available(&model));
        let toggle = lyrics_review_rect(&now);
        assert_eq!(
            hit_test(&model, toggle.x + 4.0, toggle.y + 4.0),
            Some(ControlId::LyricsReviewMenu)
        );
        let (generate, models, online) = lyrics_unavailable_action_rects(now.lyrics);
        assert_eq!(
            hit_test(
                &model,
                generate.x + generate.w * 0.5,
                generate.y + generate.h * 0.5
            ),
            Some(ControlId::LyricsGenerate)
        );
        assert_eq!(
            hit_test(&model, models.x + models.w * 0.5, models.y + models.h * 0.5),
            Some(ControlId::LyricsModels)
        );
        assert_eq!(
            hit_test(&model, online.x + online.w * 0.5, online.y + online.h * 0.5),
            Some(ControlId::LyricsOnlineSearch)
        );
        assert!(lyrics_preserved_result(&model).is_none());

        let loading = LyricsResolution::Loading {
            identity: identity.clone(),
            intent: LyricsIntent::Playback,
        };
        let model = lyrics_view(
            &theme,
            layout,
            &ui,
            &library,
            &player,
            &queue,
            &progress,
            &settings,
            &scroll,
            &[],
            &loading,
        );
        assert!(lyrics_retry_rect(&model, now.lyrics).is_none());

        let lines = vec![ciacco_core::models::LyricsLine {
            time_ms: 1_000,
            text: "Verso conservado".into(),
            words: Vec::new(),
        }];
        let preserved = LyricsResult {
            source: LyricsSource::Lrc,
            text: "Verso conservado".into(),
            is_synced: true,
            lines: lines.clone(),
            ..Default::default()
        };
        let failed = LyricsResolution::Failed {
            identity,
            intent: LyricsIntent::Refresh,
            message: "sin conexión".into(),
            preserved: Some(preserved),
        };
        let model = lyrics_view(
            &theme, layout, &ui, &library, &player, &queue, &progress, &settings, &scroll, &lines,
            &failed,
        );
        assert!(lyrics_preserved_result(&model).is_some());
        assert_eq!(preserved_status_message(&model), Some("sin conexión"));
        let retry =
            lyrics_retry_rect(&model, now.lyrics).expect("reintento sobre letra conservada");
        assert!(retry.y > now.lyrics.y + now.lyrics.h * 0.8);
        assert_eq!(
            hit_test(&model, retry.x + 4.0, retry.y + 4.0),
            Some(ControlId::LyricsRetry)
        );

        let restricted = LyricsResolution::Restricted {
            identity: LyricsTrackIdentity::from_track(&ciacco_core::models::Track {
                id: 7,
                path: r"C:\Music\song.flac".into(),
                title: "Canción".into(),
                artists: vec!["Artista".into()],
                duration_ms: 60_000,
                ..Default::default()
            }),
            intent: LyricsIntent::Playback,
            reason: LyricsRestriction::InternetPermissionDenied,
            preserved: None,
        };
        let model = lyrics_view(
            &theme,
            layout,
            &ui,
            &library,
            &player,
            &queue,
            &progress,
            &settings,
            &scroll,
            &[],
            &restricted,
        );
        assert!(lyrics_retry_rect(&model, now.lyrics).is_some());
        assert!(
            restriction_message(LyricsRestriction::InternetPermissionDenied).contains("Internet")
        );

        let mut editor_ui = crate::state::UiState::default();
        editor_ui.open_now_playing();
        editor_ui.lyrics_editor_open = true;
        editor_ui.lyrics_editor_draft = "[00:01.00]Texto".into();
        let editor = lyrics_editor_geometry(&now);
        let editor_model = lyrics_view(
            &theme,
            layout,
            &editor_ui,
            &library,
            &player,
            &queue,
            &progress,
            &settings,
            &scroll,
            &[],
            &empty,
        );
        assert_eq!(
            hit_test(&editor_model, editor.save.x + 4.0, editor.save.y + 4.0),
            Some(ControlId::LyricsEditorSave)
        );
        assert_eq!(
            hit_test(&editor_model, editor.cancel.x + 4.0, editor.cancel.y + 4.0),
            Some(ControlId::LyricsEditorCancel)
        );
        assert_eq!(
            hit_test(&editor_model, editor.align.x + 4.0, editor.align.y + 4.0),
            Some(ControlId::LyricsAlign)
        );
        assert_eq!(
            hit_test(
                &editor_model,
                now.lyrics_refresh.x + 4.0,
                now.lyrics_refresh.y + 4.0
            ),
            None,
            "el editor modal bloquea la barra de herramientas"
        );
        editor_ui.lyrics_alignment_active = true;
        let align_model = lyrics_view(
            &theme,
            layout,
            &editor_ui,
            &library,
            &player,
            &queue,
            &progress,
            &settings,
            &scroll,
            &[],
            &empty,
        );
        assert_eq!(
            hit_test(&align_model, editor.align.x + 4.0, editor.align.y + 4.0),
            Some(ControlId::LyricsAlignCancel)
        );
    }

    struct LyricsEditorFixture {
        theme: crate::theme::Theme,
        ui: crate::state::UiState,
        library: crate::state::LibraryData,
        player: ciacco_core::contracts::PlayerSnapshot,
        queue: Vec<ciacco_core::contracts::QueueItem>,
        progress: ciacco_core::models::PlaybackProgress,
        settings: ciacco_core::models::AppSettings,
        scroll: crate::views::ScrollState,
        lines: Vec<ciacco_core::models::LyricsLine>,
        resolution: LyricsResolution,
    }

    impl LyricsEditorFixture {
        fn new(local: bool) -> Self {
            let track = ciacco_core::models::Track {
                id: if local { 7 } else { 0 },
                path: if local {
                    r"C:\Music\song.flac".into()
                } else {
                    "plugin://fixture/song".into()
                },
                title: "Canción".into(),
                artists: vec!["Artista".into()],
                duration_ms: 60_000,
                ..Default::default()
            };
            let identity =
                ciacco_core::integrations::lyrics::LyricsTrackIdentity::from_track(&track);
            let resolution = LyricsResolution::Empty {
                identity,
                intent: ciacco_core::integrations::lyrics::LyricsIntent::Playback,
            };
            let mut ui = crate::state::UiState::default();
            ui.open_now_playing();
            ui.lyrics_editor_open = true;
            ui.lyrics_editor_draft = "[00:01.00]Texto".into();
            ui.lyrics_editor_track = Some((track.id, track.path.clone()));
            let player = ciacco_core::contracts::PlayerSnapshot {
                track_id: Some(track.id),
                ..Default::default()
            };
            let queue = vec![ciacco_core::contracts::QueueItem::from(&track)];
            let progress = ciacco_core::models::PlaybackProgress {
                is_playing: true,
                is_paused: false,
                track_id: Some(track.id),
                position_ms: 1_500,
                duration_ms: 60_000,
                level: 0.0,
                level_low: 0.0,
                level_mid: 0.0,
                level_high: 0.0,
                stereo_pan: 0.0,
                kick_impulse: 0.0,
                meters: ciacco_core::models::AudioMeters::default(),
            };
            Self {
                theme: crate::theme::Theme::dark(),
                ui,
                library: crate::state::LibraryData::default(),
                player,
                queue,
                progress,
                settings: ciacco_core::models::AppSettings::default(),
                scroll: crate::views::ScrollState::default(),
                lines: Vec::new(),
                resolution,
            }
        }

        fn model(&self, layout: ShellLayout) -> ViewModel<'_> {
            ViewModel {
                palettes: None,
                theme: &self.theme,
                layout,
                ui: &self.ui,
                library: &self.library,
                plugins: &[],
                player: &self.player,
                queue: &self.queue,
                progress: &self.progress,
                settings: &self.settings,
                loading: false,
                scroll: &self.scroll,
                hover: None,
                now_tab: 0,
                now_quiet: 0.0,
                current_disliked: false,
                lyrics: &self.lines,
                lyrics_resolution: Some(&self.resolution),
                current_cover_path: None,
                effect: None,
                single_click_play: true,
                dpr: 1.0,
                managed_playlist: None,
                local_align_status: None,
                bundled_plugins: &[],
                plugin_catalogue: &[],
            }
        }
    }

    #[test]
    fn lyrics_editor_geometry_fits_export_and_confirmation_at_supported_sizes() {
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            let layout = ShellLayout::compute(width, height, false, true);
            let now = geometry(layout);
            let editor = lyrics_editor_geometry(&now);
            for rect in [
                editor.panel,
                editor.title,
                editor.subtitle,
                editor.notice,
                editor.text_area,
                editor.align,
                editor.export,
                editor.save,
                editor.restore,
                editor.cancel,
            ] {
                assert!(rect.is_valid(), "{width}x{height}: {rect:?}");
                assert!(
                    rect.x >= editor.panel.x && rect.right() <= editor.panel.right() + 0.01,
                    "{width}x{height}: {rect:?}"
                );
                assert!(
                    rect.y >= editor.panel.y && rect.bottom() <= editor.panel.bottom() + 0.01,
                    "{width}x{height}: {rect:?}"
                );
            }
            assert!(editor.title.right() <= editor.notice.x);
            assert!(editor.notice.bottom() <= editor.subtitle.y);
            assert!(editor.subtitle.bottom() <= editor.text_area.y);
            assert!(editor.text_area.bottom() <= editor.save.y);
            assert!(editor.align.right() < editor.export.x);
            assert!(editor.export.right() < editor.save.x);
            assert!(editor.save.right() < editor.restore.x);
            assert!(editor.restore.right() < editor.cancel.x);
            assert_eq!(editor.align.y, editor.export.y);
            assert_eq!(editor.export.y, editor.save.y);
            assert_eq!(editor.save.y, editor.restore.y);
            assert_eq!(editor.restore.y, editor.cancel.y);
            assert!(estimated_text_width("Revisar borrador de letra", 20.0) <= editor.title.w);
            assert!(estimated_text_width("Exportar copia", 12.0) < editor.export.w);
            assert!(estimated_text_width("Descartar y cerrar", 12.0) < editor.save.w);
            assert!(estimated_text_width("Seguir editando", 12.0) < editor.cancel.w);
            assert!(lyrics_editor_viewport_rows(layout) >= 15);
            for line in RESTORE_CONFIRM_LINES
                .iter()
                .chain(DISCARD_CONFIRM_LINES.iter())
            {
                assert!(
                    estimated_text_width(line, EDITOR_FONT_SIZE)
                        <= editor.text_area.w - 24.0 + 0.01,
                    "{width}x{height}: {line}"
                );
            }
            for mode in [
                LyricsEditorMode::Edit,
                LyricsEditorMode::RestoreConfirm,
                LyricsEditorMode::DiscardConfirm,
            ] {
                assert!(
                    estimated_text_width(lyrics_editor_subtitle(mode), 12.0)
                        <= editor.subtitle.w + 0.01
                );
            }
        }
    }

    #[test]
    fn lyrics_editor_export_is_hit_testable_locally_and_disabled_for_remote_tracks() {
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            let layout = ShellLayout::compute(width, height, false, true);
            let now = geometry(layout);
            let editor = lyrics_editor_geometry(&now);
            let local = LyricsEditorFixture::new(true);
            let local_model = local.model(layout);
            assert!(lyrics_editor_export_enabled(&local_model));
            assert_eq!(
                lyrics_editor_buttons(&local_model, &editor)
                    .into_iter()
                    .map(|button| button.control)
                    .collect::<Vec<_>>(),
                vec![
                    ControlId::LyricsAlign,
                    ControlId::LyricsEditorExport,
                    ControlId::LyricsEditorSave,
                    ControlId::LyricsRestore,
                    ControlId::LyricsEditorCancel,
                ]
            );
            let center_x = editor.export.x + editor.export.w * 0.5;
            let center_y = editor.export.y + editor.export.h * 0.5;
            assert_eq!(
                hit_test(&local_model, center_x, center_y),
                Some(ControlId::LyricsEditorExport)
            );
            assert_eq!(
                hit_test(&local_model, editor.export.right() - 0.5, center_y),
                Some(ControlId::LyricsEditorExport)
            );

            let remote = LyricsEditorFixture::new(false);
            let remote_model = remote.model(layout);
            assert!(!lyrics_editor_export_enabled(&remote_model));
            assert!(hit_test(&remote_model, center_x, center_y).is_none());
            assert_eq!(
                hit_test(
                    &remote_model,
                    editor.save.x + editor.save.w * 0.5,
                    editor.save.y + 4.0
                ),
                Some(ControlId::LyricsEditorSave)
            );
        }

        let layout = ShellLayout::compute(960.0, 620.0, false, true);
        let mut fixture = LyricsEditorFixture::new(true);
        fixture.ui.lyrics_editor_track = None;
        fixture
            .library
            .tracks
            .push(ciacco_core::library::CatalogTrack::from_track(
                ciacco_core::models::Track {
                    id: 7,
                    path: r"C:\Music\song.flac".into(),
                    ..Default::default()
                },
            ));
        assert!(lyrics_editor_export_enabled(&fixture.model(layout)));
        fixture.library.tracks[0].track.path = "https://example.invalid/song.flac".into();
        assert!(!lyrics_editor_export_enabled(&fixture.model(layout)));
        fixture.ui.lyrics_editor_track = Some((7, "plugin://fixture/song".into()));
        assert!(!lyrics_editor_export_enabled(&fixture.model(layout)));
        fixture.ui.lyrics_editor_track = Some((7, r"C:\Music\song.flac".into()));
        assert!(lyrics_editor_export_enabled(&fixture.model(layout)));
        fixture.ui.lyrics_editor_track = Some((0, r"C:\Music\song.flac".into()));
        assert!(!lyrics_editor_export_enabled(&fixture.model(layout)));

        let mut fallback = LyricsEditorFixture::new(true);
        fallback.ui.lyrics_editor_track = None;
        fallback.library.tracks.clear();
        assert!(lyrics_editor_export_enabled(&fallback.model(layout)));
        fallback.queue[0].path = "plugin://fixture/song".into();
        assert!(!lyrics_editor_export_enabled(&fallback.model(layout)));
        fallback.queue.clear();
        fallback.player.track_id = Some(0);
        assert!(!lyrics_editor_export_enabled(&fallback.model(layout)));
        fallback.player.track_id = None;
        assert!(!lyrics_editor_export_enabled(&fallback.model(layout)));
    }

    #[test]
    fn lyrics_editor_discard_confirmation_reuses_save_and_cancel_controls() {
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            let layout = ShellLayout::compute(width, height, false, true);
            let editor = lyrics_editor_geometry(&geometry(layout));
            let mut fixture = LyricsEditorFixture::new(true);
            fixture.ui.lyrics_editor_discard_confirm = true;
            let model = fixture.model(layout);
            assert_eq!(lyrics_editor_mode(&model), LyricsEditorMode::DiscardConfirm);
            let buttons = lyrics_editor_buttons(&model, &editor);
            assert_eq!(
                buttons,
                vec![
                    LyricsEditorButton {
                        rect: editor.save,
                        label: "Descartar y cerrar",
                        control: ControlId::LyricsEditorSave,
                        enabled: true,
                    },
                    LyricsEditorButton {
                        rect: editor.cancel,
                        label: "Seguir editando",
                        control: ControlId::LyricsEditorCancel,
                        enabled: true,
                    },
                ]
            );
            assert_eq!(
                hit_test(
                    &model,
                    editor.save.x + editor.save.w * 0.5,
                    editor.save.y + editor.save.h * 0.5
                ),
                Some(ControlId::LyricsEditorSave)
            );
            assert_eq!(
                hit_test(
                    &model,
                    editor.cancel.x + editor.cancel.w * 0.5,
                    editor.cancel.y + editor.cancel.h * 0.5
                ),
                Some(ControlId::LyricsEditorCancel)
            );
            assert!(hit_test(
                &model,
                editor.export.x + editor.export.w * 0.5,
                editor.export.y + editor.export.h * 0.5
            )
            .is_none());
            assert!(hit_test(
                &model,
                editor.align.x + editor.align.w * 0.5,
                editor.align.y + editor.align.h * 0.5
            )
            .is_none());
            assert!(hit_test(
                &model,
                editor.restore.x + editor.restore.w * 0.5,
                editor.restore.y + editor.restore.h * 0.5
            )
            .is_none());
            assert!(lyrics_editor_subtitle(LyricsEditorMode::DiscardConfirm).contains("descartar"));
            assert!(DISCARD_CONFIRM_LINES
                .iter()
                .any(|line| line.contains("borrador")));
        }

        let layout = ShellLayout::compute(1280.0, 800.0, false, true);
        let editor = lyrics_editor_geometry(&geometry(layout));
        let mut fixture = LyricsEditorFixture::new(true);
        fixture.ui.lyrics_editor_discard_confirm = true;
        fixture.ui.lyrics_restore_confirm = Some((7, r"C:\Music\song.flac".into()));
        let model = fixture.model(layout);
        assert_eq!(lyrics_editor_mode(&model), LyricsEditorMode::RestoreConfirm);
        let buttons = lyrics_editor_buttons(&model, &editor);
        assert_eq!(buttons[0].control, ControlId::LyricsRestoreConfirm);
        assert_eq!(buttons[1].control, ControlId::LyricsRestoreCancel);
        assert_eq!(
            hit_test(
                &model,
                editor.save.x + editor.save.w * 0.5,
                editor.save.y + editor.save.h * 0.5
            ),
            Some(ControlId::LyricsRestoreConfirm)
        );
        assert_eq!(
            hit_test(
                &model,
                editor.cancel.x + editor.cancel.w * 0.5,
                editor.cancel.y + editor.cancel.h * 0.5
            ),
            Some(ControlId::LyricsRestoreCancel)
        );
    }

    #[test]
    fn lyrics_editor_export_notice_is_bounded_and_safely_truncated() {
        for (width, height) in [(960.0, 620.0), (1280.0, 800.0)] {
            let layout = ShellLayout::compute(width, height, false, true);
            let editor = lyrics_editor_geometry(&geometry(layout));
            let mut fixture = LyricsEditorFixture::new(true);
            let short_notice = "Copia .lrc exportada: canción.lrc";
            fixture.ui.lyrics_editor_export_notice = Some(short_notice.into());
            let model = fixture.model(layout);
            assert_eq!(
                lyrics_editor_notice_text(&model, editor.notice.w).as_deref(),
                Some(short_notice)
            );
            drop(model);

            fixture.ui.lyrics_editor_export_notice = Some(format!(
                "Copia .lrc exportada: {}canción_ñ.lrc",
                "carpeta/".repeat(80)
            ));
            let model = fixture.model(layout);
            let fitted = lyrics_editor_notice_text(&model, editor.notice.w).expect("aviso");
            assert!(fitted.ends_with('…'));
            assert!(estimated_text_width(&fitted, 12.0) <= editor.notice.w + 0.01);
            assert!(editor.notice.x >= editor.title.right() + 11.99);
            assert!(editor.notice.right() <= editor.panel.right() - 17.99);
            assert!(editor.notice.bottom() <= editor.subtitle.y);
        }

        let layout = ShellLayout::compute(960.0, 620.0, false, true);
        let mut fixture = LyricsEditorFixture::new(true);
        fixture.ui.lyrics_editor_export_notice = Some("   ".into());
        let model = fixture.model(layout);
        assert!(lyrics_editor_notice_text(&model, 400.0).is_none());
    }

    #[test]
    fn retry_is_reachable_and_does_not_overlap_unavailable_actions() {
        use ciacco_core::integrations::lyrics::{
            LyricsIntent, LyricsResolution, LyricsRestriction, LyricsTrackIdentity,
        };

        let theme = crate::theme::Theme::dark();
        let mut ui = crate::state::UiState::default();
        ui.open_now_playing();
        let library = crate::state::LibraryData::default();
        let player = ciacco_core::contracts::PlayerSnapshot {
            track_id: Some(7),
            ..Default::default()
        };
        let queue = Vec::new();
        let progress = ciacco_core::models::PlaybackProgress {
            is_playing: true,
            is_paused: false,
            track_id: Some(7),
            position_ms: 1_500,
            duration_ms: 60_000,
            level: 0.0,
            level_low: 0.0,
            level_mid: 0.0,
            level_high: 0.0,
            stereo_pan: 0.0,
            kick_impulse: 0.0,
            meters: ciacco_core::models::AudioMeters::default(),
        };
        let settings = ciacco_core::models::AppSettings::default();
        let scroll = crate::views::ScrollState::default();
        let identity = LyricsTrackIdentity {
            track_id: 7,
            path: r"C:\Music\song.flac".into(),
            title: "Canción".into(),
            artist: "Artista".into(),
            album: "Álbum".into(),
            duration_ms: Some(60_000),
        };
        let resolutions = [
            (
                "Empty",
                LyricsResolution::Empty {
                    identity: identity.clone(),
                    intent: LyricsIntent::Playback,
                },
            ),
            (
                "Failed sin preservada",
                LyricsResolution::Failed {
                    identity: identity.clone(),
                    intent: LyricsIntent::Refresh,
                    message: "sin conexión".into(),
                    preserved: None,
                },
            ),
            (
                "Restricted sin preservada",
                LyricsResolution::Restricted {
                    identity,
                    intent: LyricsIntent::Compare,
                    reason: LyricsRestriction::InternetPermissionDenied,
                    preserved: None,
                },
            ),
        ];

        for (width, height) in [(1280.0, 800.0), (960.0, 620.0)] {
            let layout = ShellLayout::compute(width, height, false, true);
            let now = geometry(layout);
            let (generate, models, online) = lyrics_unavailable_action_rects(now.lyrics);
            let review = lyrics_review_rect(&now);
            let menu = lyrics_review_menu_rects(&now);
            for (name, resolution) in &resolutions {
                let model = lyrics_view(
                    &theme,
                    layout,
                    &ui,
                    &library,
                    &player,
                    &queue,
                    &progress,
                    &settings,
                    &scroll,
                    &[],
                    resolution,
                );
                let retry = lyrics_retry_rect(&model, now.lyrics)
                    .unwrap_or_else(|| panic!("{name} sin rectángulo de reintento"));
                assert!(
                    retry.is_within(now.lyrics),
                    "{name} en {width}x{height}: {retry:?}"
                );
                for (label, other) in [
                    ("Generar", generate),
                    ("Modelos y ajustes", models),
                    ("Buscar letra en línea", online),
                    ("menú de revisión", review),
                    ("fila de revisión 1", menu[0]),
                    ("fila de revisión 2", menu[1]),
                    ("fila de revisión 3", menu[2]),
                ] {
                    assert_eq!(
                        retry.intersect(other),
                        Rect::EMPTY,
                        "{name} en {width}x{height} solapa {label}: {retry:?} vs {other:?}"
                    );
                }
                assert_eq!(
                    hit_test(&model, retry.x + 4.0, retry.y + 4.0),
                    Some(ControlId::LyricsRetry),
                    "{name} en {width}x{height}"
                );
                assert_eq!(
                    hit_test(&model, retry.x + retry.w * 0.5, retry.y + retry.h * 0.5),
                    Some(ControlId::LyricsRetry),
                    "{name} en {width}x{height}"
                );
                assert_eq!(
                    hit_test(
                        &model,
                        generate.x + generate.w * 0.5,
                        generate.y + generate.h * 0.5
                    ),
                    Some(ControlId::LyricsGenerate),
                    "{name} en {width}x{height}"
                );
                assert_eq!(
                    hit_test(&model, models.x + models.w * 0.5, models.y + models.h * 0.5),
                    Some(ControlId::LyricsModels),
                    "{name} en {width}x{height}"
                );
                assert_eq!(
                    hit_test(&model, online.x + online.w * 0.5, online.y + online.h * 0.5),
                    Some(ControlId::LyricsOnlineSearch),
                    "{name} en {width}x{height}"
                );
            }
        }
    }

    #[test]
    fn lyrics_editor_cursor_maps_first_wrapped_scrolled_and_clamped_rows() {
        for (width, height) in [(1280.0, 800.0), (960.0, 620.0)] {
            let layout = ShellLayout::compute(width, height, false, true);
            let now = geometry(layout);
            let editor = lyrics_editor_geometry(&now);
            let text_width = (editor.text_area.w - 24.0).max(80.0);
            let row_x = editor.text_area.x + 12.0;
            let row_center = |row: usize| {
                editor.text_area.y
                    + 8.0
                    + row as f32 * EDITOR_LINE_HEIGHT
                    + EDITOR_LINE_HEIGHT * 0.5
            };

            let first = "Hola mundo";
            assert_eq!(
                lyrics_editor_cursor_at(layout, first, 0, editor.text_area.x - 1.0, row_center(0)),
                None,
                "{width}x{height}: fuera a la izquierda"
            );
            assert_eq!(
                lyrics_editor_cursor_at(layout, first, 0, row_x, editor.text_area.bottom() + 1.0),
                None,
                "{width}x{height}: fuera por abajo"
            );
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    first,
                    0,
                    row_x + lyric_text_width("Ho", EDITOR_FONT_SIZE, 0.0),
                    row_center(0)
                ),
                Some(2),
                "{width}x{height}: primera fila"
            );
            assert_eq!(
                lyrics_editor_cursor_at(layout, first, 0, editor.text_area.x + 2.0, row_center(0)),
                Some(0),
                "{width}x{height}: margen izquierdo"
            );
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    first,
                    0,
                    editor.text_area.right() - 1.0,
                    row_center(0)
                ),
                Some(first.len()),
                "{width}x{height}: fin real de la primera fila"
            );
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    first,
                    0,
                    editor.text_area.x + 2.0,
                    editor.text_area.bottom() - 1.0
                ),
                Some(first.len()),
                "{width}x{height}: debajo de la última fila dibujada"
            );

            let long = "palabra ".repeat(60);
            let wrapped = wrap_editor_line(&long, text_width);
            assert!(wrapped.len() >= 2, "{width}x{height}: {wrapped:?}");
            let second = &wrapped[1];
            let prefix_len = second
                .1
                .char_indices()
                .nth(4)
                .map_or(second.1.len(), |(offset, _)| offset);
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    &long,
                    0,
                    row_x + lyric_text_width(&second.1[..prefix_len], EDITOR_FONT_SIZE, 0.0),
                    row_center(1)
                ),
                Some(second.0.start + prefix_len),
                "{width}x{height}: fila envuelta"
            );
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    &long,
                    0,
                    editor.text_area.right() - 1.0,
                    row_center(0)
                ),
                Some(wrapped[0].0.end),
                "{width}x{height}: fin real de fila envuelta, no fin total"
            );
            assert!(
                wrapped[0].0.end < long.len(),
                "{width}x{height}: la primera fila debe terminar antes del borrador"
            );
            assert_eq!(
                lyrics_editor_cursor_at(layout, &long, 0, editor.text_area.x + 2.0, row_center(1)),
                Some(second.0.start),
                "{width}x{height}: inicio de fila envuelta"
            );

            let scrolled = "primera\nsegunda\ntercera";
            let second_line_start = "primera\n".len();
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    scrolled,
                    1,
                    row_x + lyric_text_width("se", EDITOR_FONT_SIZE, 0.0),
                    row_center(0)
                ),
                Some(second_line_start + 2),
                "{width}x{height}: scroll_line=1"
            );
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    scrolled,
                    1,
                    editor.text_area.x + 2.0,
                    editor.text_area.bottom() - 1.0
                ),
                Some(scrolled.len()),
                "{width}x{height}: debajo de filas con scroll"
            );

            let last_line_start = scrolled.rfind('\n').map_or(0, |offset| offset + 1);
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    scrolled,
                    99,
                    editor.text_area.x + 2.0,
                    row_center(0)
                ),
                Some(last_line_start),
                "{width}x{height}: scroll_line fuera de rango"
            );
            assert_eq!(
                lyrics_editor_cursor_at(
                    layout,
                    scrolled,
                    usize::MAX,
                    editor.text_area.right() - 1.0,
                    row_center(0)
                ),
                Some(scrolled.len()),
                "{width}x{height}: scroll_line fuera de rango al final"
            );
        }
    }

    #[test]
    fn lyrics_editor_cursor_respects_grapheme_clusters() {
        let family = "👩‍👩‍👧‍👦";
        let draft = format!("e\u{301} {family} fin");
        let first_cluster = "e\u{301}";
        let first_width = lyric_text_width(first_cluster, EDITOR_FONT_SIZE, 0.0);
        let family_start = draft.find(family).expect("familia ZWJ");
        let family_end = family_start + family.len();
        let family_width = lyric_text_width(family, EDITOR_FONT_SIZE, 0.0);
        let prefix_width = lyric_text_width(&draft[..family_start], EDITOR_FONT_SIZE, 0.0);

        let narrow = "aaaa e\u{301}aaaa";
        let mut boundaries: Vec<usize> = lyric_clusters(narrow).map(|(offset, _)| offset).collect();
        boundaries.push(narrow.len());
        for (range, _) in wrap_editor_line(narrow, EDITOR_FONT_SIZE * 2.0) {
            assert!(
                boundaries.contains(&range.start) && boundaries.contains(&range.end),
                "{range:?}"
            );
        }

        for (width, height) in [(1280.0, 800.0), (960.0, 620.0)] {
            let layout = ShellLayout::compute(width, height, false, true);
            let now = geometry(layout);
            let editor = lyrics_editor_geometry(&now);
            let row_x = editor.text_area.x + 12.0;
            let row_y = editor.text_area.y + 8.0 + EDITOR_LINE_HEIGHT * 0.5;

            assert_eq!(
                lyrics_editor_cursor_at(layout, &draft, 0, row_x + first_width * 0.25, row_y),
                Some(0),
                "{width}x{height}: antes de e combinada"
            );
            assert_eq!(
                lyrics_editor_cursor_at(layout, &draft, 0, row_x + first_width * 0.75, row_y),
                Some(first_cluster.len()),
                "{width}x{height}: después de e combinada"
            );

            let inside_left = lyrics_editor_cursor_at(
                layout,
                &draft,
                0,
                row_x + prefix_width + family_width * 0.25,
                row_y,
            )
            .expect("cursor izquierdo en familia");
            let inside_right = lyrics_editor_cursor_at(
                layout,
                &draft,
                0,
                row_x + prefix_width + family_width * 0.75,
                row_y,
            )
            .expect("cursor derecho en familia");
            assert_eq!(inside_left, family_start, "{width}x{height}");
            assert_eq!(inside_right, family_end, "{width}x{height}");
        }
    }
}
