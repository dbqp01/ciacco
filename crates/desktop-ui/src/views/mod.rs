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
use ciacco_core::models::{AppSettings, LyricsLine, PlaybackProgress};

use crate::gfx::{EffectKind, Renderer};
use crate::layout::ShellLayout;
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
    DockCover,
    DockMute,
    DockVolume,
    QueueDismiss,
    QueueClose,
    QueueSave,
    QueueSaveSubmit,
    QueueClear,
    QueueRow(usize),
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
    CollectionArtist(usize),
    CollectionGenre(usize),
    CollectionFolder(usize),
    CollectionPlaylist(usize),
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
    pub current_cover_path: Option<&'a str>,
    pub effect: Option<EffectLayer>,
    pub single_click_play: bool,
    pub dpr: f32,
}

pub type CoverLookup<'a> = &'a mut dyn FnMut(Option<&str>, u32) -> Option<u64>;

pub fn draw(renderer: &mut Renderer, model: &ViewModel<'_>, covers: CoverLookup<'_>) {
    let theme = model.theme;
    if model.ui.now_playing_open {
        now_playing::prepare_layers(renderer, model);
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
        let started = std::time::Instant::now();
        renderer.end_frame();
        crate::profile::add(crate::profile::END_FRAME, started.elapsed());
        return;
    }
    if let Some(effect) = model.effect {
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
    let started = std::time::Instant::now();
    sidebar::draw(renderer, model);
    crate::profile::add(crate::profile::SIDEBAR, started.elapsed());
    let started = std::time::Instant::now();
    if model.ui.search_open {
        search::draw(renderer, model, covers);
    } else {
        match model.ui.route {
            Route::Home => home::draw(renderer, model, covers),
            Route::Settings => settings::draw(renderer, model),
            Route::Plugins => settings::draw_plugins(renderer, model),
            route
                if route == Route::Albums
                    || route == Route::Artists
                    || route == Route::Songs
                    || route == Route::Playlists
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
    let started = std::time::Instant::now();
    renderer.end_frame();
    crate::profile::add(crate::profile::END_FRAME, started.elapsed());
}

pub fn hit_test(model: &ViewModel<'_>, x: f32, y: f32) -> Option<ControlId> {
    if let Some(control) = shell::hit_test_model(model, x, y) {
        return Some(control);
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
            Route::Albums
            | Route::Artists
            | Route::Songs
            | Route::Playlists
            | Route::Favorites
            | Route::Genres
            | Route::Folders => collection::hit_test(model, x, y),
            _ => None,
        }
    }
}

pub fn settings_patch_for_theme(theme: &Theme) -> SettingsPatch {
    SettingsPatch {
        theme: Some(if theme.dark { "dark" } else { "light" }.to_owned()),
        ..SettingsPatch::default()
    }
}
