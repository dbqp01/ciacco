pub mod artist_detail;
pub mod collection;
pub mod common;
pub mod home;
pub mod icons;
pub mod now_playing;
pub mod playback_bar;
pub mod queue;
pub mod search;
pub mod settings;
pub mod shell;
pub mod sidebar;
pub(crate) mod sleep;

use ciacco_core::contracts::{PlayerSnapshot, QueueItem, SettingsPatch};
use ciacco_core::integrations::lyrics::LyricsResolution;
use ciacco_core::models::{AppSettings, LyricsLine, PlaybackProgress};
use ciacco_core::plugins::PluginInfo;

use self::common::{border, ellipsis, text, text_centered};
use crate::gfx::{Align, EffectKind, Renderer, Weight};
use crate::layout::{Rect, ShellLayout};
use crate::state::{LibraryData, Route, UiState};
use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlId {
    WindowBack,
    WindowMinimize,
    WindowMaximize,
    WindowClose,
    SearchField,
    SearchClear,
    SearchTab(usize),
    SidebarRoute(Route),
    SidebarPinned(Route),
    DockHeart,
    DockShuffle,
    DockPrevious,
    DockPlayPause,
    DockNext,
    DockRepeat,
    DockSeek,
    DockQueue,
    DockSleep,
    DockAmbient,
    SleepChoice(usize),
    SleepDismiss,
    DockEqualizer,
    DockLyrics,
    DockNowPlaying,
    LibraryRetry,
    LyricsRetry,
    LyricsRefresh,
    LyricsCompare,
    LyricsReviewMenu,
    LyricsGenerate,
    LyricsModels,
    LyricsOnlineSearch,
    LyricsEdit,
    LyricsVersion(usize),
    LyricsEditorSave,
    LyricsEditorCancel,
    LyricsEditorExport,
    LyricsRestore,
    LyricsRestoreConfirm,
    LyricsRestoreCancel,
    LyricsRestoreDismiss,
    LyricsAlign,
    LyricsAlignCancel,
    DockCover,
    DockMute,
    DockVolume,
    QueueDismiss,
    QueueClose,
    QueueSave,
    QueueSaveSubmit,
    QueueClear,
    QueueRow(usize),
    QueueRemove(usize),
    QueueMoveUp(usize),
    QueueMoveDown(usize),
    NowBack,
    NowTab(usize),
    NowQueue,
    NowSettings,
    NowPlayPause,
    NowPrevious,
    NowNext,
    NowShuffle,
    NowRepeat,
    NowHeart,
    NowDislike,
    NowSeek,
    NowVolume,
    NowMute,
    ContentTrack(usize),
    ContentHeart(usize),
    SelectAlbum(usize),
    CollectionPlay(bool),
    CollectionFilter,
    AlbumShuffle(usize),
    CollectionAlbum(usize),
    SearchOpenAlbum(usize),
    CollectionArtist(usize),
    ArtistBack,
    ArtistPlay(bool),
    ArtistAlbum(usize),
    CollectionGenre(usize),
    CollectionGenreAlbum(usize),
    CollectionFolder(usize),
    CollectionFolderRemove(usize),
    CollectionFolderReveal(usize),
    CollectionFolderSongs(usize),
    SongsScopeClear,
    SongsSubfoldersToggle,
    CollectionCrumb(usize),
    CollectionUp,
    CollectionSubfolder(usize),
    CollectionBack,
    CollectionFolderToggle,
    CollectionPlaylist(usize),
    SearchOpenPlaylist(usize),
    PlaylistNew,
    PlaylistEdit(usize),
    PlaylistDelete(usize),
    PlaylistImport(usize),
    PlaylistDialogSubmit,
    PlaylistDialogCancel,
    PlaylistDialogField,
    PlaylistAddToggle,
    PlaylistAddClose,
    PlaylistAddSearch,
    PlaylistAddCandidate(usize),
    PlaylistRetry,
    PlaylistPlayTrack(usize),
    PlaylistRemoveTrack(usize),
    PlaylistMoveTrackUp(usize),
    PlaylistMoveTrackDown(usize),
    PluginToggle(usize),
    PluginUninstall(usize),
    PluginExplore(usize),
    PluginInstallBundled(usize),
    PluginInstallRegistry(usize),
    PluginInstallPath,
    PluginInstallZip,
    PluginInstallUrl,
    PluginCatalogueRefresh,
    PluginCatalogueRetry(usize),
    PluginConsentAccept,
    PluginConsentCancel,
    PluginUrlField(usize),
    PluginUrlSubmit,
    PluginUrlCancel,
    PluginBrowserBack,
    PluginBrowserTab(usize),
    PluginBrowserSearchField,
    PluginBrowserSearchSubmit,
    PluginBrowserHome,
    PluginBrowserAuthStart,
    PluginBrowserAuthRefresh,
    PluginBrowserAuthLogout,
    PluginBrowserCopyCode,
    PluginBrowserOpenUrl,
    PluginBrowserImportPlaylists,
    PluginBrowserImportLikes,
    PluginBrowserImportSubscriptions,
    PluginBrowserPlay(usize),
    PluginBrowserDownload(usize),
    PluginBrowserRetry,
    PluginBrowserSearchKind(usize),
    PluginBrowserMore,
    PluginBrowserRow(usize),
    PluginBrowserDetailBack,
    PluginBrowserDetailRetry,
    PluginBrowserDetailMore,
    PluginBrowserPlayAll,
    PluginBrowserAlbumDownload,
    PluginBrowserRelated,
    PluginBrowserRadio,
    PluginBrowserTrackRadio(usize),
    PluginBrowserTrackRelated(usize),
    PluginBrowserDownloadCancel,
    PluginBrowserDownloadDismiss,
    HomePlayHero,
    HomeShuffle,
    HomeRecentMore,
    HomeAlbumStep(i8),
    HomeRecentTrack(usize),
    HomeLibraryRoute(Route),
    HomeOpenAlbum(usize),
    HomeOpenArtist(usize),
    SettingsSearch,
    SettingsCategory(usize),
    SettingsToggle(usize),
    SettingsErrorRetry,
    SettingsErrorDismiss,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollState {
    pub sidebar: f32,
    pub stage: f32,
    pub home_album: usize,
    pub queue: f32,
    pub max_sidebar: f32,
    pub max_stage: f32,
    pub max_queue: f32,
}

impl ScrollState {
    pub fn clamp(&mut self) {
        self.sidebar = self.sidebar.clamp(0.0, self.max_sidebar.max(0.0));
        self.stage = self.stage.clamp(0.0, self.max_stage.max(0.0));
        self.queue = self.queue.clamp(0.0, self.max_queue.max(0.0));
    }

    pub fn reset_stage(&mut self) {
        self.stage = 0.0;
        self.home_album = 0;
    }
}

#[derive(Clone, Copy)]
pub struct EffectLayer {
    pub kind: EffectKind,
    pub rect: crate::layout::Rect,
}

pub struct ViewModel<'a> {
    pub theme: &'a Theme,
    pub palettes:
        Option<&'a std::collections::HashMap<String, Option<ciacco_core::models::AccentPalette>>>,
    pub layout: ShellLayout,
    pub ui: &'a UiState,
    pub library: &'a LibraryData,
    pub plugins: &'a [PluginInfo],
    pub player: &'a PlayerSnapshot,
    pub queue: &'a [QueueItem],
    pub progress: &'a PlaybackProgress,
    pub settings: &'a AppSettings,
    pub loading: bool,
    pub scroll: &'a ScrollState,
    pub hover: Option<ControlId>,
    pub now_tab: usize,
    pub now_quiet: f32,
    pub current_disliked: bool,
    pub lyrics: &'a [LyricsLine],
    pub lyrics_resolution: Option<&'a LyricsResolution>,
    pub current_cover_path: Option<&'a str>,
    pub effect: Option<EffectLayer>,
    pub single_click_play: bool,
    pub dpr: f32,
    pub managed_playlist: Option<collection::ManagedPlaylistView<'a>>,
    pub local_align_status: Option<&'a ciacco_core::models::LocalAlignStatus>,
    pub bundled_plugins: &'a [ciacco_core::plugins::PluginManifest],
    pub plugin_catalogue: &'a [ciacco_core::plugins::RegistryEntry],
}

pub type CoverLookup<'a> = &'a mut dyn FnMut(Option<&str>, u32) -> Option<u64>;

fn home_layer_key(model: &ViewModel<'_>) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hash = std::collections::hash_map::DefaultHasher::new();
    model.ui.visual_revision.hash(&mut hash);
    model.ui.route.hash(&mut hash);
    model.ui.search_open.hash(&mut hash);
    model.loading.hash(&mut hash);
    model.player.track_id.hash(&mut hash);
    model.hover.hash(&mut hash);
    model.single_click_play.hash(&mut hash);
    model.theme.dark.hash(&mut hash);
    model.theme.motion.hash(&mut hash);
    model.scroll.stage.to_bits().hash(&mut hash);
    model.scroll.home_album.hash(&mut hash);
    model.dpr.to_bits().hash(&mut hash);
    for rect in [
        model.layout.window(),
        model.layout.stage,
        model.layout.sidebar,
        model.layout.footer,
        model.layout.titlebar,
    ] {
        for value in [rect.x, rect.y, rect.w, rect.h] {
            value.to_bits().hash(&mut hash);
        }
    }
    hash.finish()
}

pub fn draw(
    renderer: &mut Renderer,
    model: &ViewModel<'_>,
    notice: Option<&str>,
    covers: CoverLookup<'_>,
) {
    let theme = model.theme;
    let home_layer = (!model.ui.now_playing_open
        && !model.ui.search_open
        && model.ui.route == Route::Home
        && model.player.playing
        && !model.player.paused)
        .then(|| home_layer_key(model));
    if let Some(key) = home_layer {
        let stage = model.layout.stage;
        renderer.ensure_layer(
            "home-static",
            key,
            stage.x,
            stage.y,
            stage.w,
            stage.h,
            1.0,
            |renderer| home::draw(renderer, model, covers),
        );
    } else {
        renderer.remove_layer("home-static");
    }
    if model.ui.now_playing_open {
        now_playing::prepare_layers(renderer, model);
    } else {
        now_playing::release_layers(renderer);
    }
    renderer.begin_frame(theme.bg);
    if model.ui.now_playing_open {
        let started = std::time::Instant::now();
        now_playing::draw(renderer, model, covers);
        crate::profile::add(crate::profile::NOW_TOTAL, started.elapsed());
        if model.layout.queue_open.is_some() && model.ui.queue_open {
            let started = std::time::Instant::now();
            queue::draw(renderer, model, covers);
            crate::profile::add(crate::profile::QUEUE_DRAWER, started.elapsed());
        }
        sleep::draw(renderer, model);
        let started = std::time::Instant::now();
        shell::draw(renderer, model);
        crate::profile::add(crate::profile::SHELL, started.elapsed());
        draw_lyrics_restore_notice(renderer, model);
        if let Some(notice) = notice {
            draw_notice(renderer, model, notice);
        }
        let started = std::time::Instant::now();
        renderer.end_frame();
        crate::profile::add(crate::profile::END_FRAME, started.elapsed());
        return;
    }
    if let Some(effect) = model.effect {
        if model.ui.route != Route::Settings {
            renderer.push_clip(effect.rect.x, effect.rect.y, effect.rect.w, effect.rect.h);
            let started = std::time::Instant::now();
            renderer.draw_effect(
                effect.kind,
                effect.rect.x,
                effect.rect.y,
                effect.rect.w,
                effect.rect.h,
                if model.ui.route == Route::Home && !model.ui.search_open {
                    if theme.dark {
                        0.58
                    } else {
                        0.66
                    }
                } else {
                    1.0
                },
            );
            renderer.pop_clip();
            crate::profile::add(crate::profile::EFFECT_DRAW, started.elapsed());
        }
    }
    let started = std::time::Instant::now();
    sidebar::draw(renderer, model);
    crate::profile::add(crate::profile::SIDEBAR, started.elapsed());
    let started = std::time::Instant::now();
    if model.ui.search_open {
        search::draw(renderer, model, covers);
    } else {
        match model.ui.route {
            Route::Home => {
                let cached =
                    home_layer.is_some_and(|key| renderer.draw_layer("home-static", key, 1.0));
                if !cached {
                    home::draw(renderer, model, covers);
                }
            }
            Route::Settings => settings::draw(renderer, model),
            Route::Plugins => settings::draw_plugins(renderer, model),
            Route::Artists if model.ui.selected_artist.is_some() => {
                if artist_detail::geometry(model).is_some() {
                    artist_detail::draw(renderer, model, covers);
                } else {
                    collection::draw(renderer, model, covers);
                }
            }
            Route::Playlists => {
                collection::draw(renderer, model, covers);
                if let Some(view) = model.managed_playlist.as_ref() {
                    collection::draw_managed_playlist(renderer, model, view);
                }
            }
            route
                if route == Route::Albums
                    || route == Route::Artists
                    || route == Route::Songs
                    || route == Route::Favorites
                    || route == Route::Genres
                    || route == Route::Folders =>
            {
                collection::draw(renderer, model, covers)
            }
            _ => home::draw(renderer, model, covers),
        }
    }
    crate::profile::add(crate::profile::MAIN_VIEW, started.elapsed());
    if !model.ui.now_playing_open {
        let started = std::time::Instant::now();
        playback_bar::draw(renderer, model, covers);
        crate::profile::add(crate::profile::PLAYBACK_BAR, started.elapsed());
    }
    if model.layout.queue_open.is_some() && model.ui.queue_open {
        let started = std::time::Instant::now();
        queue::draw(renderer, model, covers);
        crate::profile::add(crate::profile::QUEUE_DRAWER, started.elapsed());
    }
    sleep::draw(renderer, model);
    let started = std::time::Instant::now();
    shell::draw(renderer, model);
    crate::profile::add(crate::profile::SHELL, started.elapsed());
    draw_library_error(renderer, model);
    draw_lyrics_restore_notice(renderer, model);
    if let Some(notice) = notice {
        draw_notice(renderer, model, notice);
    }
    let started = std::time::Instant::now();
    renderer.end_frame();
    crate::profile::add(crate::profile::END_FRAME, started.elapsed());
}

fn draw_notice(renderer: &mut Renderer, model: &ViewModel<'_>, message: &str) {
    let theme = model.theme;
    let width = (model.layout.width - 64.0).clamp(220.0, 560.0);
    let rect = Rect {
        x: (model.layout.width - width) * 0.5,
        y: (model.layout.height - 92.0).max(model.layout.titlebar.h + 16.0),
        w: width,
        h: 36.0,
    };
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        10.0,
        theme
            .elevated
            .with_alpha(if theme.dark { 0.94 } else { 0.97 }),
    );
    border(renderer, rect, 10.0, theme.warning);
    text_centered(
        renderer,
        &ellipsis(message, 92),
        Rect {
            x: rect.x + 14.0,
            y: rect.y,
            w: rect.w - 28.0,
            h: rect.h,
        },
        12.2,
        Weight::Medium,
        Align::Center,
        theme.text,
    );
}

pub fn library_error_rect(layout: ShellLayout) -> Rect {
    let stage = layout.stage;
    Rect {
        x: stage.x + 16.0,
        y: stage.y + 12.0,
        w: (stage.w - 32.0).max(200.0),
        h: 44.0,
    }
}

pub fn library_retry_rect(layout: ShellLayout) -> Rect {
    let rect = library_error_rect(layout);
    Rect {
        x: rect.x + rect.w - 122.0,
        y: rect.y + 6.0,
        w: 112.0,
        h: rect.h - 12.0,
    }
}

fn draw_library_error(renderer: &mut Renderer, model: &ViewModel<'_>) {
    if model.ui.now_playing_open {
        return;
    }
    let Some(error) = model.ui.library_error.as_deref() else {
        return;
    };
    let theme = model.theme;
    let rect = library_error_rect(model.layout);
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        10.0,
        theme
            .elevated
            .with_alpha(if theme.dark { 0.96 } else { 0.98 }),
    );
    border(renderer, rect, 10.0, theme.warning);
    let button = library_retry_rect(model.layout);
    let hovered = model.hover == Some(ControlId::LibraryRetry) && !model.loading;
    renderer.draw_rect(
        button.x,
        button.y,
        button.w,
        button.h,
        7.0,
        if model.loading {
            theme.glass_input
        } else if hovered {
            theme.accent
        } else {
            theme.hover
        },
    );
    text_centered(
        renderer,
        if model.loading {
            "Reintentando…"
        } else {
            "Reintentar"
        },
        button,
        11.6,
        Weight::SemiBold,
        Align::Center,
        theme.text,
    );
    let text_rect = Rect {
        x: rect.x + 14.0,
        y: rect.y,
        w: (button.x - rect.x - 22.0).max(40.0),
        h: rect.h,
    };
    renderer.push_clip(text_rect.x, text_rect.y, text_rect.w, text_rect.h);
    text(
        renderer,
        &format!("No se pudo cargar la biblioteca: {}", ellipsis(error, 96)),
        text_rect,
        12.2,
        Weight::Medium,
        Align::Left,
        theme.text,
    );
    renderer.pop_clip();
}

fn lyrics_restore_rect(layout: ShellLayout) -> Rect {
    let width = (layout.width - 200.0).clamp(260.0, 640.0);
    Rect {
        x: (layout.width - width) * 0.5,
        y: 3.0,
        w: width,
        h: 43.0,
    }
}

fn lyrics_restore_dismiss_rect(rect: Rect) -> Rect {
    Rect {
        x: rect.right() - 27.0,
        y: rect.y + 6.0,
        w: 20.0,
        h: 20.0,
    }
}

fn draw_lyrics_restore_notice(renderer: &mut Renderer, model: &ViewModel<'_>) {
    let Some(message) = model.ui.lyrics_restore_notice.as_deref() else {
        return;
    };
    let theme = model.theme;
    let rect = lyrics_restore_rect(model.layout);
    renderer.draw_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        10.0,
        theme
            .elevated
            .with_alpha(if theme.dark { 0.97 } else { 0.99 }),
    );
    border(renderer, rect, 10.0, theme.accent);
    text(
        renderer,
        "Letra restaurada",
        Rect {
            x: rect.x + 14.0,
            y: rect.y + 3.0,
            w: rect.w - 56.0,
            h: 12.0,
        },
        9.6,
        Weight::Bold,
        Align::Left,
        theme.accent,
    );
    let max_chars = (((rect.w - 58.0) / 5.8) as usize).clamp(30, 104);
    let lines = wrap_two_lines(message, max_chars);
    for (index, line) in lines.iter().enumerate() {
        text(
            renderer,
            line,
            Rect {
                x: rect.x + 14.0,
                y: rect.y + 15.5 + index as f32 * 12.5,
                w: rect.w - 46.0,
                h: 12.0,
            },
            10.4,
            Weight::Normal,
            Align::Left,
            theme.text,
        );
    }
    let dismiss = lyrics_restore_dismiss_rect(rect);
    let hovered = model.hover == Some(ControlId::LyricsRestoreDismiss);
    renderer.draw_rect(
        dismiss.x,
        dismiss.y,
        dismiss.w,
        dismiss.h,
        6.0,
        if hovered {
            theme.hover
        } else {
            theme.glass_input
        },
    );
    text_centered(
        renderer,
        "×",
        dismiss,
        12.0,
        Weight::SemiBold,
        Align::Center,
        theme.text_secondary,
    );
}

fn wrap_two_lines(message: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::with_capacity(2);
    let mut current = String::new();
    let mut truncated = false;
    for word in message.split_whitespace() {
        let extra = if current.is_empty() {
            word.chars().count()
        } else {
            word.chars().count() + 1
        };
        if current.chars().count() + extra > max_chars && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
            if lines.len() == 2 {
                truncated = true;
                break;
            }
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.extend(word.chars().filter(|ch| !ch.is_control()));
    }
    if !truncated && !current.is_empty() {
        if lines.len() < 2 {
            lines.push(current);
        } else {
            truncated = true;
        }
    }
    if truncated {
        if let Some(last) = lines.last_mut() {
            if last.chars().count() >= max_chars {
                *last = ellipsis(last, max_chars);
            } else if !last.ends_with('…') {
                last.push('…');
            }
        }
    }
    lines
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    if let Some(control) = shell::hit_test_model(model, x, y) {
        return Some(control);
    }
    if model.ui.library_error.is_some()
        && !model.ui.now_playing_open
        && library_error_rect(model.layout).contains(x, y)
    {
        if !model.loading && library_retry_rect(model.layout).contains(x, y) {
            return Some(ControlId::LibraryRetry);
        }
        return None;
    }
    if model.ui.lyrics_restore_notice.is_some() && lyrics_restore_rect(model.layout).contains(x, y)
    {
        return if lyrics_restore_dismiss_rect(lyrics_restore_rect(model.layout)).contains(x, y) {
            Some(ControlId::LyricsRestoreDismiss)
        } else {
            None
        };
    }
    if let Some(id) = sleep::hit_test(model, x, y) {
        return Some(id);
    }
    if model.ui.now_playing_open && model.ui.queue_open {
        if let Some(queue_rect) = model.layout.queue_open {
            if queue_rect.contains(x, y) {
                return queue::hit_test(model, x, y);
            }
            // `Main.qml`'s outside-press layer dismisses the drawer while
            // the shell window actions above it remain reachable.
            return Some(ControlId::QueueDismiss);
        }
    }
    if model.ui.now_playing_open {
        return now_playing::hit_test(model, x, y);
    }
    if let Some(queue_rect) = model.layout.queue_open {
        if queue_rect.contains(x, y) {
            return queue::hit_test(model, x, y);
        }
        if y >= model.layout.sidebar.y && y < model.layout.footer.y {
            return Some(ControlId::QueueDismiss);
        }
    }
    if model.layout.sidebar.contains(x, y) {
        if let Some(control) = sidebar::hit_test(model, x, y) {
            return Some(control);
        }
    }
    if model.layout.footer.contains(x, y) {
        if let Some(control) = playback_bar::hit_test(model, x, y) {
            return Some(control);
        }
    }
    let blocked_by_queue = model
        .layout
        .queue_open
        .is_some_and(|queue_rect| queue_rect.contains(x, y));
    if blocked_by_queue || !model.layout.stage.contains(x, y) {
        return None;
    }
    if model.ui.search_open {
        search::hit_test(model, x, y)
    } else {
        match model.ui.route {
            Route::Home => home::hit_test(model, x, y),
            Route::Settings => settings::hit_test(model, x, y),
            Route::Plugins => settings::plugins_hit_test(model, x, y),
            Route::Artists => {
                if let Some(control) = artist_detail::hit_test(model, x, y) {
                    return Some(control);
                }
                if model.ui.selected_artist.is_some() && artist_detail::geometry(model).is_some() {
                    return None;
                }
                collection::hit_test(model, x, y)
            }
            Route::Playlists => {
                if let Some(view) = model.managed_playlist.as_ref() {
                    if let Some(control) = collection::managed_playlist_hit_test(model, view, x, y)
                    {
                        return Some(managed_playlist_control_id(control));
                    }
                }
                collection::hit_test(model, x, y)
            }
            Route::Albums | Route::Songs | Route::Favorites | Route::Genres | Route::Folders => {
                collection::hit_test(model, x, y)
            }
        }
    }
}

fn managed_playlist_control_id(control: collection::ManagedPlaylistControl) -> ControlId {
    use collection::ManagedPlaylistControl as Control;
    match control {
        Control::AddToggle => ControlId::PlaylistAddToggle,
        Control::AddClose => ControlId::PlaylistAddClose,
        Control::AddSearch => ControlId::PlaylistAddSearch,
        Control::AddCandidate(index) => ControlId::PlaylistAddCandidate(index),
        Control::Retry => ControlId::PlaylistRetry,
        Control::PlayTrack(index) => ControlId::PlaylistPlayTrack(index),
        Control::RemoveTrack(index) => ControlId::PlaylistRemoveTrack(index),
        Control::MoveTrackUp(index) => ControlId::PlaylistMoveTrackUp(index),
        Control::MoveTrackDown(index) => ControlId::PlaylistMoveTrackDown(index),
    }
}

pub fn settings_patch_for_theme(theme: &Theme) -> SettingsPatch {
    SettingsPatch {
        theme: Some(if theme.dark { "dark" } else { "light" }.to_owned()),
        ..SettingsPatch::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Route;
    use ciacco_core::contracts::PlayerSnapshot;
    use ciacco_core::models::{AppSettings, AudioMeters, PlaybackProgress};

    #[allow(clippy::too_many_arguments)]
    fn model<'a>(
        theme: &'a Theme,
        layout: ShellLayout,
        ui: &'a UiState,
        library: &'a LibraryData,
        player: &'a PlayerSnapshot,
        progress: &'a PlaybackProgress,
        settings: &'a AppSettings,
        scroll: &'a ScrollState,
        queue: &'a [QueueItem],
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
            lyrics: &[],
            lyrics_resolution: None,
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
    fn library_error_banner_routes_retry_and_blocks_clicks_behind_it() {
        let theme = Theme::dark();
        let layout = ShellLayout::compute(1280.0, 800.0, false, false);
        let mut ui = UiState {
            route: Route::Home,
            library_error: Some("get_tracks: base temporalmente bloqueada".into()),
            ..UiState::default()
        };
        let library = LibraryData::default();
        let player = PlayerSnapshot::default();
        let progress = PlaybackProgress {
            is_playing: false,
            is_paused: false,
            track_id: None,
            position_ms: 0,
            duration_ms: 0,
            level: 0.0,
            level_low: 0.0,
            level_mid: 0.0,
            level_high: 0.0,
            stereo_pan: 0.0,
            kick_impulse: 0.0,
            meters: AudioMeters::default(),
        };
        let settings = AppSettings::default();
        let scroll = ScrollState::default();
        let queue: Vec<QueueItem> = Vec::new();
        let view = model(
            &theme, layout, &ui, &library, &player, &progress, &settings, &scroll, &queue,
        );
        let retry = library_retry_rect(layout);
        let banner = library_error_rect(layout);
        assert!(banner.contains(retry.x + 1.0, retry.y + 1.0));
        assert_eq!(
            hit_test(&view, retry.x + retry.w * 0.5, retry.y + retry.h * 0.5),
            Some(ControlId::LibraryRetry)
        );
        assert_eq!(
            hit_test(&view, banner.x + 10.0, banner.y + banner.h * 0.5),
            None
        );
        let mut loading_view = model(
            &theme, layout, &ui, &library, &player, &progress, &settings, &scroll, &queue,
        );
        loading_view.loading = true;
        assert_eq!(
            hit_test(
                &loading_view,
                retry.x + retry.w * 0.5,
                retry.y + retry.h * 0.5
            ),
            None
        );
        ui.library_error = None;
        let view = model(
            &theme, layout, &ui, &library, &player, &progress, &settings, &scroll, &queue,
        );
        assert_eq!(
            hit_test(&view, retry.x + retry.w * 0.5, retry.y + retry.h * 0.5),
            None
        );
    }

    #[test]
    fn lyrics_restore_wrap_keeps_two_bounded_lines() {
        let message = "Letra anterior restaurada en Ciacco. El .lrc difiere y no se sobrescribió; confirma para reemplazarlo (se guardará una copia .bak).";
        let lines = wrap_two_lines(message, 36);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|line| line.chars().count() <= 36));
        assert!(lines[1].ends_with('…'));
    }
}
