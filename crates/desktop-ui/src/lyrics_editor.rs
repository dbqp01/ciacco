//! Pure editing state for the lyrics modal.
//!
//! The editor owns the text buffer, cursor, selection, and vertical scroll. It
//! never touches the operating-system clipboard by itself: copy, cut, and paste
//! go through the injected [`Clipboard`] trait in [`LyricsEditor::handle_key`].

use std::fmt;
use std::ops::Range;

/// Same byte ceiling as `ciacco_core`'s persisted LRC versions.
pub const MAX_LYRICS_EDITOR_BYTES: usize = 2 * 1024 * 1024;
pub const DEFAULT_VIEWPORT_ROWS: usize = 16;
const MAX_EXPORT_STEM_CHARS: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    Home,
    End,
    DocumentStart,
    DocumentEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKey {
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    Backspace,
    Delete,
    Enter,
    Escape,
    A,
    C,
    X,
    V,
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EditorModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EditorRequest {
    #[default]
    None,
    Save,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyOutcome {
    pub handled: bool,
    pub changed: bool,
    pub request: EditorRequest,
    pub clipboard_error: Option<String>,
}

impl KeyOutcome {
    fn handled(changed: bool) -> Self {
        Self {
            handled: true,
            changed,
            request: EditorRequest::None,
            clipboard_error: None,
        }
    }

    fn request(request: EditorRequest) -> Self {
        Self {
            handled: true,
            changed: false,
            request,
            clipboard_error: None,
        }
    }

    fn clipboard_failed(message: String) -> Self {
        Self {
            handled: true,
            changed: false,
            request: EditorRequest::None,
            clipboard_error: Some(message),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EditOutcome {
    pub changed: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricsValidationError {
    Empty,
    TooLarge {
        bytes: usize,
        max_bytes: usize,
    },
    MalformedTimestamp {
        line: usize,
    },
    OutOfOrderTimestamps {
        line: usize,
        previous_ms: u64,
        time_ms: u64,
    },
}

impl fmt::Display for LyricsValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("Escribe una letra antes de guardar."),
            Self::TooLarge { bytes, max_bytes } => write!(
                formatter,
                "La letra ocupa {bytes} bytes; el máximo permitido es {max_bytes} bytes."
            ),
            Self::MalformedTimestamp { line } => {
                write!(
                    formatter,
                    "El tiempo de la línea {line} no es un LRC válido. "
                )?;
                formatter.write_str("Usa [mm:ss.xx] o escribe la letra sin marcas de tiempo.")
            }
            Self::OutOfOrderTimestamps {
                line,
                previous_ms,
                time_ms,
            } => {
                write!(
                    formatter,
                    "Los tiempos de la línea {line} deben ser crecientes "
                )?;
                write!(
                    formatter,
                    "({time_ms} ms aparece después de {previous_ms} ms)."
                )
            }
        }
    }
}

impl std::error::Error for LyricsValidationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsExportCopy {
    pub text: String,
    pub suggested_file_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorPosition {
    pub line: usize,
    pub column: usize,
    pub byte_in_line: usize,
}

/// Injected clipboard boundary. Implementations map this to the OS clipboard;
/// tests use an in-memory double.
pub trait Clipboard {
    fn read_text(&mut self) -> Result<String, String>;
    fn write_text(&mut self, text: &str) -> Result<(), String>;
}

#[derive(Debug, Clone)]
pub struct LyricsEditor {
    text: String,
    original: String,
    cursor: usize,
    anchor: Option<usize>,
    preferred_column: Option<usize>,
    scroll_line: usize,
    viewport_rows: usize,
    undo_stack: Vec<EditorSnapshot>,
    redo_stack: Vec<EditorSnapshot>,
}

#[derive(Debug, Clone)]
struct EditorSnapshot {
    text: String,
    cursor: usize,
    anchor: Option<usize>,
    preferred_column: Option<usize>,
    scroll_line: usize,
}

const MAX_HISTORY_STEPS: usize = 100;
const MAX_HISTORY_BYTES: usize = 4 * 1024 * 1024;

impl LyricsEditor {
    /// Opens a draft with the cursor at the end, normalizing line endings to
    /// `\n`, dropping other control characters, and bounding the text to
    /// [`MAX_LYRICS_EDITOR_BYTES`] without splitting a grapheme cluster.
    pub fn new(text: impl Into<String>) -> Self {
        let normalized = normalize_input(&text.into());
        let (limited, _) = limited_prefix(&normalized, MAX_LYRICS_EDITOR_BYTES);
        let original = limited.to_owned();
        let mut editor = Self {
            text: original.clone(),
            original,
            cursor: limited.len(),
            anchor: None,
            preferred_column: None,
            scroll_line: 0,
            viewport_rows: DEFAULT_VIEWPORT_ROWS,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };
        editor.ensure_cursor_visible();
        editor
    }

    pub fn with_viewport_rows(text: impl Into<String>, viewport_rows: usize) -> Self {
        let mut editor = Self::new(text);
        editor.set_viewport_rows(viewport_rows);
        editor
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn original_text(&self) -> &str {
        &self.original
    }

    /// Whether the current draft differs from the text loaded into this editor.
    /// Editing back to the original text clears the flag again.
    pub fn dirty(&self) -> bool {
        self.text != self.original
    }

    /// Makes the current draft the new clean baseline. Returns whether there
    /// were unsaved changes before updating it.
    pub fn mark_saved(&mut self) -> bool {
        let was_dirty = self.dirty();
        if was_dirty {
            self.original.clone_from(&self.text);
        }
        was_dirty
    }

    pub fn cursor_byte(&self) -> usize {
        self.cursor
    }

    pub fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.anchor?;
        if anchor == self.cursor {
            return None;
        }
        Some(anchor.min(self.cursor)..anchor.max(self.cursor))
    }

    pub fn selected_text(&self) -> Option<&str> {
        self.selection().map(|range| &self.text[range])
    }

    pub fn has_selection(&self) -> bool {
        self.selection().is_some()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn viewport_rows(&self) -> usize {
        self.viewport_rows
    }

    pub fn scroll_line(&self) -> usize {
        self.scroll_line
    }

    pub fn max_scroll_line(&self) -> usize {
        self.line_count().saturating_sub(self.viewport_rows)
    }

    pub fn line_count(&self) -> usize {
        self.text.bytes().filter(|byte| *byte == b'\n').count() + 1
    }

    pub fn lines(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        LogicalLines {
            remainder: Some(&self.text),
            next_index: 0,
        }
    }

    pub fn visible_line_range(&self) -> Range<usize> {
        let total = self.line_count();
        let start = self.scroll_line.min(total);
        let end = self
            .scroll_line
            .saturating_add(self.viewport_rows)
            .min(total);
        start..end
    }

    pub fn visible_lines(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        let first = self.scroll_line;
        let rows = self.viewport_rows;
        self.lines().skip(first).take(rows)
    }

    pub fn cursor_position(&self) -> CursorPosition {
        let before = &self.text[..self.cursor];
        let line = before.bytes().filter(|byte| *byte == b'\n').count();
        let line_start = before.rfind('\n').map_or(0, |index| index + 1);
        let column = grapheme_count(&self.text[line_start..self.cursor]);
        CursorPosition {
            line,
            column,
            byte_in_line: self.cursor - line_start,
        }
    }

    pub fn cursor_row(&self) -> Option<usize> {
        let line = self.cursor_position().line;
        let end = self.scroll_line.saturating_add(self.viewport_rows);
        (self.scroll_line..end)
            .contains(&line)
            .then_some(line - self.scroll_line)
    }

    pub fn line_bounds(&self, line: usize) -> Option<Range<usize>> {
        let start = line_start(&self.text, line)?;
        let end = self.text[start..]
            .find('\n')
            .map_or(self.text.len(), |offset| start + offset);
        Some(start..end)
    }

    /// Selection range local to `line`, in bytes, for highlighting one row.
    pub fn line_selection(&self, line: usize) -> Option<Range<usize>> {
        let selection = self.selection()?;
        let bounds = self.line_bounds(line)?;
        let start = selection.start.max(bounds.start);
        let end = selection.end.min(bounds.end);
        (start < end).then(|| (start - bounds.start)..(end - bounds.start))
    }

    /// Cursor offset local to `line`, in bytes, or `None` when the caret is on
    /// another logical line.
    pub fn line_cursor_byte(&self, line: usize) -> Option<usize> {
        let bounds = self.line_bounds(line)?;
        (bounds.start..=bounds.end)
            .contains(&self.cursor)
            .then_some(self.cursor - bounds.start)
    }

    pub fn set_viewport_rows(&mut self, rows: usize) {
        self.viewport_rows = rows.max(1);
        self.scroll_line = self.scroll_line.min(self.max_scroll_line());
        self.ensure_cursor_visible();
    }

    pub fn set_scroll_line(&mut self, line: usize) -> bool {
        let next = line.min(self.max_scroll_line());
        let changed = next != self.scroll_line;
        self.scroll_line = next;
        changed
    }

    pub fn scroll_by(&mut self, delta: isize) -> bool {
        let current = self.scroll_line;
        let next = if delta < 0 {
            current.saturating_sub(delta.unsigned_abs())
        } else {
            current.saturating_add(delta as usize)
        }
        .min(self.max_scroll_line());
        let changed = next != current;
        self.scroll_line = next;
        changed
    }

    pub fn ensure_cursor_visible(&mut self) -> bool {
        let previous = self.scroll_line;
        let line = self.cursor_position().line;
        let rows = self.viewport_rows.max(1);
        if line < self.scroll_line {
            self.scroll_line = line;
        } else if line >= self.scroll_line.saturating_add(rows) {
            self.scroll_line = line.saturating_add(1).saturating_sub(rows);
        }
        self.scroll_line = self.scroll_line.min(self.max_scroll_line());
        self.scroll_line != previous
    }

    pub fn set_cursor(&mut self, byte: usize) -> bool {
        self.set_selection(byte, byte)
    }

    /// Sets an explicit selection. Both endpoints snap down to a grapheme
    /// boundary; equal endpoints clear the selection.
    pub fn set_selection(&mut self, anchor: usize, cursor: usize) -> bool {
        let anchor = snap_to_boundary(&self.text, anchor);
        let cursor = snap_to_boundary(&self.text, cursor);
        let next_anchor = (anchor != cursor).then_some(anchor);
        let changed = self.cursor != cursor || self.anchor != next_anchor;
        self.cursor = cursor;
        self.anchor = next_anchor;
        self.preferred_column = None;
        let scrolled = self.ensure_cursor_visible();
        changed || scrolled
    }

    pub fn select_all(&mut self) -> bool {
        if self.text.is_empty() {
            self.anchor = None;
            self.cursor = 0;
            self.preferred_column = None;
            return false;
        }
        let changed = self.cursor != self.text.len() || self.anchor != Some(0);
        self.cursor = self.text.len();
        self.anchor = Some(0);
        self.preferred_column = None;
        let scrolled = self.ensure_cursor_visible();
        changed || scrolled
    }

    pub fn move_cursor(&mut self, motion: Motion, extend_selection: bool) -> bool {
        let previous_cursor = self.cursor;
        let previous_anchor = self.anchor;
        let previous_scroll = self.scroll_line;

        match motion {
            Motion::Left | Motion::Right => {
                let forward = matches!(motion, Motion::Right);
                let target = if !extend_selection {
                    if let Some(selection) = self.selection() {
                        if forward {
                            selection.end
                        } else {
                            selection.start
                        }
                    } else if forward {
                        next_grapheme_boundary(&self.text, self.cursor)
                    } else {
                        prev_grapheme_boundary(&self.text, self.cursor)
                    }
                } else if forward {
                    next_grapheme_boundary(&self.text, self.cursor)
                } else {
                    prev_grapheme_boundary(&self.text, self.cursor)
                };
                self.set_target(target, extend_selection);
                self.preferred_column = None;
            }
            Motion::WordLeft | Motion::WordRight => {
                let forward = matches!(motion, Motion::WordRight);
                let target = if !extend_selection && self.has_selection() {
                    let selection = self.selection().unwrap_or(self.cursor..self.cursor);
                    if forward {
                        selection.end
                    } else {
                        selection.start
                    }
                } else if forward {
                    word_right(&self.text, self.cursor)
                } else {
                    word_left(&self.text, self.cursor)
                };
                self.set_target(target, extend_selection);
                self.preferred_column = None;
            }
            Motion::Up | Motion::Down => {
                let position = self.cursor_position();
                let desired_column = self.preferred_column.unwrap_or(position.column);
                self.preferred_column = Some(desired_column);
                let total_lines = self.line_count();
                let target = match motion {
                    Motion::Up if position.line == 0 => 0,
                    Motion::Up => self.byte_at_column(position.line - 1, desired_column),
                    Motion::Down if position.line + 1 >= total_lines => self.text.len(),
                    Motion::Down => self.byte_at_column(position.line + 1, desired_column),
                    _ => self.cursor,
                };
                self.set_target(target, extend_selection);
            }
            Motion::Home => {
                let bounds = self.line_bounds(self.cursor_position().line);
                let target = bounds.map_or(0, |bounds| bounds.start);
                self.set_target(target, extend_selection);
                self.preferred_column = None;
            }
            Motion::End => {
                let bounds = self.line_bounds(self.cursor_position().line);
                let target = bounds.map_or(self.text.len(), |bounds| bounds.end);
                self.set_target(target, extend_selection);
                self.preferred_column = None;
            }
            Motion::DocumentStart => {
                self.set_target(0, extend_selection);
                self.preferred_column = None;
            }
            Motion::DocumentEnd => {
                self.set_target(self.text.len(), extend_selection);
                self.preferred_column = None;
            }
        }

        self.ensure_cursor_visible();
        self.cursor != previous_cursor
            || self.anchor != previous_anchor
            || self.scroll_line != previous_scroll
    }

    /// Replaces the selection (or inserts at the caret) with sanitized text.
    pub fn insert_text(&mut self, input: &str) -> EditOutcome {
        let normalized = normalize_input(input);
        if normalized.is_empty() {
            return EditOutcome::default();
        }
        let range = self.selection().unwrap_or(self.cursor..self.cursor);
        let remaining = MAX_LYRICS_EDITOR_BYTES.saturating_sub(self.text.len() - range.len());
        let (prefix, truncated) = limited_prefix(&normalized, remaining);
        if prefix.is_empty() {
            return EditOutcome {
                changed: false,
                truncated,
            };
        }

        self.record_change();
        let anchor = range.start;
        let mut new_cursor = anchor + prefix.len();
        self.text.replace_range(range, prefix);
        if !is_grapheme_boundary_at(&self.text, new_cursor) {
            new_cursor = next_grapheme_boundary(&self.text, new_cursor);
        }
        self.cursor = new_cursor;
        self.anchor = None;
        self.preferred_column = None;
        self.ensure_cursor_visible();
        EditOutcome {
            changed: true,
            truncated,
        }
    }

    pub fn backspace(&mut self) -> bool {
        let range = if let Some(selection) = self.selection() {
            Some(selection)
        } else if self.cursor > 0 {
            Some(prev_grapheme_boundary(&self.text, self.cursor)..self.cursor)
        } else {
            None
        };
        range.is_some_and(|range| self.delete_range(range))
    }

    pub fn delete_forward(&mut self) -> bool {
        let range = if let Some(selection) = self.selection() {
            Some(selection)
        } else if self.cursor < self.text.len() {
            Some(self.cursor..next_grapheme_boundary(&self.text, self.cursor))
        } else {
            None
        };
        range.is_some_and(|range| self.delete_range(range))
    }

    pub fn cut_selection(&mut self) -> Option<String> {
        let range = self.selection()?;
        let removed = self.text[range.clone()].to_owned();
        self.delete_range(range).then_some(removed)
    }

    pub fn validate_for_save(&self) -> Result<(), LyricsValidationError> {
        validate_lyrics_for_save(&self.text)
    }

    /// Builds an in-memory copy for the clipboard or an explicit export
    /// destination. It never persists lyrics or writes a sidecar file.
    pub fn export_copy(&self, track_title: &str) -> LyricsExportCopy {
        LyricsExportCopy {
            text: self.text.clone(),
            suggested_file_name: suggested_lyrics_export_filename(track_title),
        }
    }

    /// Maps a key plus modifiers to editing operations. Text input is not
    /// handled here; call [`Self::insert_text`] with the event's printable text.
    pub fn handle_key(
        &mut self,
        key: EditorKey,
        modifiers: EditorModifiers,
        clipboard: &mut dyn Clipboard,
    ) -> KeyOutcome {
        let ctrl = modifiers.ctrl && !modifiers.alt;
        let extend_selection = modifiers.shift;
        match key {
            EditorKey::Escape => KeyOutcome::request(EditorRequest::Cancel),
            EditorKey::Enter => {
                if ctrl {
                    KeyOutcome::request(EditorRequest::Save)
                } else if !modifiers.alt {
                    KeyOutcome::handled(self.insert_text("\n").changed)
                } else {
                    KeyOutcome::default()
                }
            }
            EditorKey::ArrowLeft if !modifiers.alt => {
                let motion = if ctrl { Motion::WordLeft } else { Motion::Left };
                KeyOutcome::handled(self.move_cursor(motion, extend_selection))
            }
            EditorKey::ArrowRight if !modifiers.alt => {
                let motion = if ctrl {
                    Motion::WordRight
                } else {
                    Motion::Right
                };
                KeyOutcome::handled(self.move_cursor(motion, extend_selection))
            }
            EditorKey::ArrowUp if !modifiers.alt => {
                KeyOutcome::handled(self.move_cursor(Motion::Up, extend_selection))
            }
            EditorKey::ArrowDown if !modifiers.alt => {
                KeyOutcome::handled(self.move_cursor(Motion::Down, extend_selection))
            }
            EditorKey::Home if !modifiers.alt => {
                let motion = if ctrl {
                    Motion::DocumentStart
                } else {
                    Motion::Home
                };
                KeyOutcome::handled(self.move_cursor(motion, extend_selection))
            }
            EditorKey::End if !modifiers.alt => {
                let motion = if ctrl {
                    Motion::DocumentEnd
                } else {
                    Motion::End
                };
                KeyOutcome::handled(self.move_cursor(motion, extend_selection))
            }
            EditorKey::Backspace if !modifiers.alt => KeyOutcome::handled(self.backspace()),
            EditorKey::Delete if !modifiers.alt => KeyOutcome::handled(self.delete_forward()),
            EditorKey::A if ctrl => KeyOutcome::handled(self.select_all()),
            EditorKey::C if ctrl => {
                let Some(selected) = self.selected_text().map(String::from) else {
                    return KeyOutcome::handled(false);
                };
                match clipboard.write_text(&selected) {
                    Ok(()) => KeyOutcome::handled(false),
                    Err(error) => KeyOutcome::clipboard_failed(clipboard_failure(
                        "No se pudo copiar al portapapeles",
                        error,
                    )),
                }
            }
            EditorKey::X if ctrl => {
                let Some(selected) = self.selected_text().map(String::from) else {
                    return KeyOutcome::handled(false);
                };
                match clipboard.write_text(&selected) {
                    Ok(()) => KeyOutcome::handled(self.cut_selection().is_some()),
                    Err(error) => KeyOutcome::clipboard_failed(clipboard_failure(
                        "No se pudo cortar al portapapeles",
                        error,
                    )),
                }
            }
            EditorKey::V if ctrl => match clipboard.read_text() {
                Ok(text) => KeyOutcome::handled(self.insert_text(&text).changed),
                Err(error) => KeyOutcome::clipboard_failed(clipboard_failure(
                    "No se pudo pegar desde el portapapeles",
                    error,
                )),
            },
            EditorKey::Undo if ctrl => {
                let changed = if modifiers.shift {
                    self.redo()
                } else {
                    self.undo()
                };
                KeyOutcome::handled(changed)
            }
            EditorKey::Redo if ctrl => KeyOutcome::handled(self.redo()),
            _ => KeyOutcome::default(),
        }
    }

    fn set_target(&mut self, target: usize, extend_selection: bool) {
        if extend_selection {
            let anchor = self.anchor.unwrap_or(self.cursor);
            self.anchor = (anchor != target).then_some(anchor);
            self.cursor = target;
        } else {
            self.anchor = None;
            self.cursor = target;
        }
    }

    fn byte_at_column(&self, line: usize, column: usize) -> usize {
        let Some(bounds) = self.line_bounds(line) else {
            return self.text.len();
        };
        let slice = &self.text[bounds.start..bounds.end];
        let mut index = 0usize;
        for _ in 0..column {
            if index >= slice.len() {
                break;
            }
            index = next_grapheme_boundary(slice, index);
        }
        bounds.start + index
    }

    fn delete_range(&mut self, range: Range<usize>) -> bool {
        if range.start >= range.end {
            return false;
        }
        self.record_change();
        let start = range.start;
        self.text.replace_range(range, "");
        self.cursor = snap_to_boundary(&self.text, start);
        self.anchor = None;
        self.preferred_column = None;
        self.ensure_cursor_visible();
        true
    }

    fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot {
            text: self.text.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
            preferred_column: self.preferred_column,
            scroll_line: self.scroll_line,
        }
    }

    fn record_change(&mut self) {
        let snapshot = self.snapshot();
        Self::push_history(&mut self.undo_stack, snapshot);
        self.redo_stack.clear();
    }

    fn push_history(stack: &mut Vec<EditorSnapshot>, snapshot: EditorSnapshot) {
        let mut bytes = stack.iter().map(|entry| entry.text.len()).sum::<usize>();
        while !stack.is_empty()
            && (stack.len() >= MAX_HISTORY_STEPS
                || bytes.saturating_add(snapshot.text.len()) > MAX_HISTORY_BYTES)
        {
            bytes = bytes.saturating_sub(stack.remove(0).text.len());
        }
        stack.push(snapshot);
    }

    fn restore(&mut self, snapshot: EditorSnapshot) {
        let EditorSnapshot {
            text,
            cursor,
            anchor,
            preferred_column,
            scroll_line,
        } = snapshot;
        self.cursor = snap_to_boundary(&text, cursor);
        self.anchor = anchor
            .map(|value| snap_to_boundary(&text, value))
            .filter(|value| *value != self.cursor);
        self.preferred_column = preferred_column;
        self.text = text;
        self.scroll_line = scroll_line.min(self.max_scroll_line());
        self.ensure_cursor_visible();
    }

    /// Restores the state before the latest edit and moves the current state
    /// to the redo stack. Returns whether the text changed.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        let current = self.snapshot();
        Self::push_history(&mut self.redo_stack, current);
        self.restore(previous);
        true
    }

    /// Reapplies the latest undone edit. Returns whether the text changed.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = self.snapshot();
        Self::push_history(&mut self.undo_stack, current);
        self.restore(next);
        true
    }
}

/// Validates a lyrics draft without modifying the editor or any persistent
/// state. Plain lyrics are accepted; timestamped drafts must use valid LRC
/// brackets in non-decreasing order.
pub fn validate_lyrics_for_save(draft: &str) -> Result<(), LyricsValidationError> {
    if draft.len() > MAX_LYRICS_EDITOR_BYTES {
        return Err(LyricsValidationError::TooLarge {
            bytes: draft.len(),
            max_bytes: MAX_LYRICS_EDITOR_BYTES,
        });
    }
    if draft
        .trim()
        .trim_start_matches('\u{feff}')
        .trim()
        .is_empty()
    {
        return Err(LyricsValidationError::Empty);
    }

    let mut previous_line_time = None;
    for (index, raw_line) in draft.lines().enumerate() {
        let line = if index == 0 {
            raw_line.trim_start().trim_start_matches('\u{feff}').trim()
        } else {
            raw_line.trim()
        };
        if line.is_empty() {
            continue;
        }
        validate_lrc_line(line, index + 1, &mut previous_line_time)?;
    }
    Ok(())
}

/// Suggests a bare `.lrc` filename for an explicit export copy. Separators,
/// reserved Windows names, control characters, and traversal dots are removed.
pub fn suggested_lyrics_export_filename(track_title: &str) -> String {
    let mut stem = String::new();
    let mut pending_space = false;
    for character in track_title.chars() {
        let replace_with_space = character.is_control()
            || character.is_whitespace()
            || matches!(
                character,
                '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '.'
            );
        if replace_with_space {
            if !stem.is_empty() {
                pending_space = true;
            }
            continue;
        }
        if pending_space {
            stem.push(' ');
            pending_space = false;
        }
        stem.push(character);
    }
    let mut stem: String = stem.trim().chars().take(MAX_EXPORT_STEM_CHARS).collect();
    stem = stem.trim().to_owned();
    if stem.is_empty() {
        stem.push_str("letra");
    }
    if is_windows_reserved_stem(&stem) {
        stem.insert(0, '_');
    }
    format!("{stem}.lrc")
}

fn validate_lrc_line(
    line: &str,
    line_number: usize,
    previous_line_time: &mut Option<u64>,
) -> Result<(), LyricsValidationError> {
    let mut cursor = line;
    let mut first_time = None;
    let mut previous_time = None;

    while let Some(rest) = cursor.strip_prefix('[') {
        let Some(close) = rest.find(']') else {
            if looks_like_timestamp_attempt(rest) {
                return Err(LyricsValidationError::MalformedTimestamp { line: line_number });
            }
            break;
        };
        let tag = &rest[..close];
        let after = &rest[close + 1..];
        if is_lrc_metadata_tag(tag) {
            cursor = after;
            continue;
        }
        let Some(time_ms) = parse_lrc_timestamp_ms(tag) else {
            if looks_like_timestamp_attempt(tag) {
                return Err(LyricsValidationError::MalformedTimestamp { line: line_number });
            }
            break;
        };

        if let Some(previous_ms) = previous_time {
            if time_ms < previous_ms {
                return Err(LyricsValidationError::OutOfOrderTimestamps {
                    line: line_number,
                    previous_ms,
                    time_ms,
                });
            }
        }
        if first_time.is_none() {
            if let Some(previous_ms) = *previous_line_time {
                if time_ms < previous_ms {
                    return Err(LyricsValidationError::OutOfOrderTimestamps {
                        line: line_number,
                        previous_ms,
                        time_ms,
                    });
                }
            }
            first_time = Some(time_ms);
        }
        previous_time = Some(time_ms);
        cursor = after;
    }

    if let Some(time_ms) = first_time {
        *previous_line_time = Some(time_ms);
    }
    Ok(())
}

fn is_lrc_metadata_tag(tag: &str) -> bool {
    let Some((key, _)) = tag.split_once(':') else {
        return false;
    };
    !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_alphabetic())
}

fn looks_like_timestamp_attempt(tag: &str) -> bool {
    let candidate = tag.trim_start_matches(|character| character == '[' || character == ' ');
    let starts_with_digit = candidate
        .as_bytes()
        .first()
        .is_some_and(|byte| byte.is_ascii_digit());
    starts_with_digit && (candidate.contains(':') || candidate.contains('.'))
}

fn parse_lrc_timestamp_ms(tag: &str) -> Option<u64> {
    let (minutes, rest) = tag.split_once(':')?;
    if minutes.is_empty() || !minutes.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let (seconds, fraction) = if let Some((seconds, fraction)) = rest.split_once('.') {
        (seconds, Some(fraction))
    } else if let Some((seconds, fraction)) = rest.split_once(':') {
        (seconds, Some(fraction))
    } else {
        (rest, None)
    };
    if seconds.is_empty() || !seconds.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let minutes = minutes.parse::<u64>().ok()?;
    let seconds = seconds.parse::<u64>().ok()?;
    if seconds >= 60 {
        return None;
    }
    let millis = match fraction {
        None => 0,
        Some(fraction) => {
            if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let mut millis = 0u64;
            for (index, digit) in fraction.bytes().take(3).enumerate() {
                let scale = match index {
                    0 => 100,
                    1 => 10,
                    _ => 1,
                };
                millis += u64::from(digit - b'0') * scale;
            }
            millis
        }
    };
    minutes
        .checked_mul(60_000)?
        .checked_add(seconds.checked_mul(1_000)?)?
        .checked_add(millis)
}

fn is_windows_reserved_stem(stem: &str) -> bool {
    let upper = stem.trim().to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = upper.as_bytes();
    bytes.len() == 4
        && (upper.starts_with("COM") || upper.starts_with("LPT"))
        && matches!(bytes[3], b'1'..=b'9')
}

#[derive(Debug, Clone)]
struct LogicalLines<'a> {
    remainder: Option<&'a str>,
    next_index: usize,
}

impl<'a> Iterator for LogicalLines<'a> {
    type Item = (usize, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        let remainder = self.remainder?;
        let index = self.next_index;
        self.next_index += 1;
        if let Some(newline) = remainder.find('\n') {
            let line = &remainder[..newline];
            self.remainder = Some(&remainder[newline + 1..]);
            Some((index, line))
        } else {
            self.remainder = None;
            Some((index, remainder))
        }
    }
}

fn clipboard_failure(prefix: &str, error: String) -> String {
    let detail = error.trim();
    if detail.is_empty() {
        format!("{prefix}.")
    } else {
        format!("{prefix}: {detail}")
    }
}

fn normalize_input(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                output.push('\n');
            }
            '\n' => output.push('\n'),
            character if !character.is_control() => output.push(character),
            _ => {}
        }
    }
    output
}

fn limited_prefix(text: &str, max_bytes: usize) -> (&str, bool) {
    if text.len() <= max_bytes {
        return (text, false);
    }
    let mut last_boundary = 0usize;
    let mut index = 0usize;
    while index < text.len() {
        if index > max_bytes {
            break;
        }
        last_boundary = index;
        index = next_grapheme_boundary(text, index);
    }
    (&text[..last_boundary], true)
}

fn line_start(text: &str, target_line: usize) -> Option<usize> {
    if target_line == 0 {
        return Some(0);
    }
    let mut current_line = 0usize;
    for (index, _) in text.match_indices('\n') {
        current_line += 1;
        if current_line == target_line {
            return Some(index + 1);
        }
    }
    None
}

fn grapheme_count(text: &str) -> usize {
    let mut count = 0usize;
    let mut index = 0usize;
    while index < text.len() {
        count += 1;
        index = next_grapheme_boundary(text, index);
    }
    count
}

fn word_left(text: &str, cursor: usize) -> usize {
    let mut position = snap_to_boundary(text, cursor);
    while position > 0 {
        let previous = prev_grapheme_boundary(text, position);
        if !text[previous..position].chars().all(char::is_whitespace) {
            break;
        }
        position = previous;
    }
    while position > 0 {
        let previous = prev_grapheme_boundary(text, position);
        if text[previous..position].chars().all(char::is_whitespace) {
            break;
        }
        position = previous;
    }
    position
}

fn word_right(text: &str, cursor: usize) -> usize {
    let mut position = snap_to_boundary(text, cursor);
    while position < text.len() {
        let next = next_grapheme_boundary(text, position);
        if !text[position..next].chars().all(char::is_whitespace) {
            break;
        }
        position = next;
    }
    while position < text.len() {
        let next = next_grapheme_boundary(text, position);
        if text[position..next].chars().all(char::is_whitespace) {
            break;
        }
        position = next;
    }
    position
}

fn snap_to_boundary(text: &str, index: usize) -> usize {
    let mut candidate = index.min(text.len());
    while !text.is_char_boundary(candidate) {
        candidate -= 1;
    }
    while candidate > 0 && !is_grapheme_boundary_at(text, candidate) {
        candidate = prev_grapheme_boundary(text, candidate);
    }
    candidate
}

fn is_grapheme_boundary_at(text: &str, index: usize) -> bool {
    if index == 0 || index == text.len() {
        return true;
    }
    if !text.is_char_boundary(index) {
        return false;
    }
    let Some(left) = text[..index].chars().next_back() else {
        return true;
    };
    let Some(right) = text[index..].chars().next() else {
        return true;
    };
    let left_index = index - left.len_utf8();
    is_grapheme_break(text, left_index, left, right)
}

fn is_grapheme_break(text: &str, left_index: usize, left: char, right: char) -> bool {
    if left == '\r' && right == '\n' {
        return false;
    }
    if right == '\u{200D}' || is_extend(right) {
        return false;
    }
    if left == '\u{200D}' {
        return false;
    }
    if is_regional_indicator(left) && is_regional_indicator(right) {
        return regional_run_ending_at(text, left_index, left).is_multiple_of(2);
    }
    true
}

fn next_grapheme_boundary(text: &str, index: usize) -> usize {
    let start = snap_to_boundary(text, index);
    if start >= text.len() {
        return text.len();
    }
    let mut end = start;
    let mut previous: Option<(usize, char)> = None;
    for (offset, character) in text[start..].char_indices() {
        let absolute = start + offset;
        if previous.is_some_and(|(previous_index, previous_char)| {
            is_grapheme_break(text, previous_index, previous_char, character)
        }) {
            break;
        }
        end = absolute + character.len_utf8();
        previous = Some((absolute, character));
    }
    end
}

fn prev_grapheme_boundary(text: &str, index: usize) -> usize {
    let mut end = index.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    while end > 0 {
        let Some((previous_index, previous_char)) = text[..end].char_indices().next_back() else {
            return 0;
        };
        if previous_index == 0 {
            return 0;
        }
        let Some((before_index, before_char)) = text[..previous_index].char_indices().next_back()
        else {
            return 0;
        };
        if is_grapheme_break(text, before_index, before_char, previous_char) {
            return previous_index;
        }
        end = previous_index;
    }
    0
}

fn regional_run_ending_at(text: &str, index: usize, character: char) -> usize {
    let end = index + character.len_utf8();
    let mut count = 0usize;
    for (_, candidate) in text[..end].char_indices().rev() {
        if is_regional_indicator(candidate) {
            count += 1;
        } else {
            break;
        }
    }
    count
}

fn is_regional_indicator(character: char) -> bool {
    matches!(character as u32, 0x1F1E6..=0x1F1FF)
}

fn is_extend(character: char) -> bool {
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
            | 0x0711
            | 0x0730..=0x074A
            | 0x07A6..=0x07B0
            | 0x07EB..=0x07F3
            | 0x0816..=0x0819
            | 0x081B..=0x0823
            | 0x0825..=0x0827
            | 0x0829..=0x082D
            | 0x0859..=0x085B
            | 0x08D3..=0x08FF
            | 0x093A..=0x093C
            | 0x0941..=0x0948
            | 0x094D
            | 0x0951..=0x0957
            | 0x0962..=0x0963
            | 0x0981
            | 0x09BC
            | 0x09C1..=0x09C4
            | 0x09CD
            | 0x09E2..=0x09E3
            | 0x0A01..=0x0A02
            | 0x0A3C
            | 0x0A41..=0x0A42
            | 0x0A47..=0x0A48
            | 0x0A4B..=0x0A4D
            | 0x0A51
            | 0x0A70..=0x0A71
            | 0x0A75
            | 0x0A81..=0x0A82
            | 0x0ABC
            | 0x0AC1..=0x0AC5
            | 0x0AC7..=0x0AC8
            | 0x0ACD
            | 0x0AE2..=0x0AE3
            | 0x0B01
            | 0x0B3C
            | 0x0B3F
            | 0x0B41..=0x0B44
            | 0x0B4D
            | 0x0B56
            | 0x0B62..=0x0B63
            | 0x0B82
            | 0x0BC0
            | 0x0BCD
            | 0x0C00
            | 0x0C3E..=0x0C40
            | 0x0C46..=0x0C48
            | 0x0C4A..=0x0C4D
            | 0x0C55..=0x0C56
            | 0x0C62..=0x0C63
            | 0x0C81
            | 0x0CBC
            | 0x0CC6
            | 0x0CCC..=0x0CCD
            | 0x0CE2..=0x0CE3
            | 0x0D00..=0x0D01
            | 0x0D3B..=0x0D3C
            | 0x0D41..=0x0D44
            | 0x0D4D
            | 0x0D62..=0x0D63
            | 0x0DCA
            | 0x0DD2..=0x0DD4
            | 0x0DD6
            | 0x0E31
            | 0x0E34..=0x0E3A
            | 0x0E47..=0x0E4E
            | 0x0EB1
            | 0x0EB4..=0x0EBC
            | 0x0EC8..=0x0ECD
            | 0x0F18..=0x0F19
            | 0x0F35
            | 0x0F37
            | 0x0F39
            | 0x0F71..=0x0F7E
            | 0x0F80..=0x0F84
            | 0x0F86..=0x0F87
            | 0x0F8D..=0x0F97
            | 0x0F99..=0x0FBC
            | 0x0FC6
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200C
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0xFF9E..=0xFF9F
            | 0x1F3FB..=0x1F3FF
            | 0xE0020..=0xE007F
            | 0xE0100..=0xE01EF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeClipboard {
        text: Option<String>,
        writes: Vec<String>,
        fail_read: Option<String>,
        fail_write: Option<String>,
    }

    impl Clipboard for FakeClipboard {
        fn read_text(&mut self) -> Result<String, String> {
            if let Some(error) = self.fail_read.clone() {
                return Err(error);
            }
            Ok(self.text.clone().unwrap_or_default())
        }

        fn write_text(&mut self, text: &str) -> Result<(), String> {
            if let Some(error) = self.fail_write.clone() {
                return Err(error);
            }
            let text = text.to_owned();
            self.writes.push(text.clone());
            self.text = Some(text);
            Ok(())
        }
    }

    fn ctrl() -> EditorModifiers {
        EditorModifiers {
            ctrl: true,
            shift: false,
            alt: false,
        }
    }

    fn ctrl_shift() -> EditorModifiers {
        EditorModifiers {
            ctrl: true,
            shift: true,
            alt: false,
        }
    }

    #[test]
    fn grapheme_motion_deletion_and_snapping_keep_unicode_clusters_whole() {
        let combining = "e\u{0301}";
        let flag = "🇪🇸";
        let family = "👨\u{200D}👩\u{200D}👧\u{200D}👦";
        let source = format!("{combining}{flag}{family}");
        let mut editor = LyricsEditor::new(&source);

        assert_eq!(editor.cursor_byte(), source.len());
        assert!(editor.move_cursor(Motion::Left, false));
        assert_eq!(editor.cursor_byte(), combining.len() + flag.len());
        assert!(editor.move_cursor(Motion::Left, false));
        assert_eq!(editor.cursor_byte(), combining.len());
        assert!(editor.move_cursor(Motion::Left, false));
        assert_eq!(editor.cursor_byte(), 0);
        assert!(editor.move_cursor(Motion::Right, false));
        assert_eq!(editor.cursor_byte(), combining.len());
        assert!(is_grapheme_boundary_at(editor.text(), editor.cursor_byte()));

        let mut combining_editor = LyricsEditor::new("ae\u{0301}b");
        assert!(combining_editor.set_cursor(4));
        assert!(combining_editor.backspace());
        assert_eq!(combining_editor.text(), "ab");
        assert_eq!(combining_editor.cursor_byte(), 1);

        let mut flag_editor = LyricsEditor::new(format!("x{flag}y"));
        assert!(flag_editor.set_cursor(1));
        assert!(flag_editor.delete_forward());
        assert_eq!(flag_editor.text(), "xy");
        assert_eq!(flag_editor.cursor_byte(), 1);

        let mut family_editor = LyricsEditor::new(format!("{family}!"));
        assert!(family_editor.set_cursor(0));
        assert!(family_editor.delete_forward());
        assert_eq!(family_editor.text(), "!");
        assert_eq!(family_editor.cursor_byte(), 0);

        let mut snap_editor = LyricsEditor::new(combining);
        assert!(snap_editor.set_selection(1, 1));
        assert_eq!(snap_editor.cursor_byte(), 0);
        assert!(!snap_editor.has_selection());
    }

    #[test]
    fn shift_selection_replaces_and_plain_motion_collapses_to_edges() {
        let mut editor = LyricsEditor::new("hola mundo");
        assert!(editor.move_cursor(Motion::Home, true));
        assert_eq!(editor.selection(), Some(0..10));
        assert_eq!(editor.selected_text(), Some("hola mundo"));

        assert!(editor.move_cursor(Motion::Right, false));
        assert_eq!(editor.cursor_byte(), 10);
        assert_eq!(editor.selection(), None);

        assert!(editor.move_cursor(Motion::Left, true));
        assert!(editor.move_cursor(Motion::Left, true));
        assert_eq!(editor.selection(), Some(8..10));
        let outcome = editor.insert_text("ñ");
        assert!(outcome.changed);
        assert_eq!(editor.text(), "hola munñ");
        assert_eq!(editor.cursor_byte(), editor.text().len());
        assert_eq!(editor.selection(), None);

        editor.set_selection(2, 5);
        assert!(editor.move_cursor(Motion::Left, false));
        assert_eq!(editor.cursor_byte(), 2);
        assert_eq!(editor.selection(), None);

        editor.set_selection(2, 5);
        assert!(editor.move_cursor(Motion::Right, false));
        assert_eq!(editor.cursor_byte(), 5);
        assert_eq!(editor.selection(), None);
    }

    #[test]
    fn select_all_copy_cut_and_paste_use_only_the_injected_clipboard() {
        let mut editor = LyricsEditor::new("uno dos");
        let mut clipboard = FakeClipboard::default();

        let copy_without_selection = editor.handle_key(EditorKey::C, ctrl(), &mut clipboard);
        assert!(copy_without_selection.handled);
        assert!(!copy_without_selection.changed);
        assert!(clipboard.writes.is_empty());
        assert!(clipboard.text.is_none());

        let select = editor.handle_key(EditorKey::A, ctrl(), &mut clipboard);
        assert!(select.handled && select.changed);
        assert_eq!(editor.selection(), Some(0..7));

        let copy = editor.handle_key(EditorKey::C, ctrl(), &mut clipboard);
        assert!(copy.handled && !copy.changed);
        assert_eq!(clipboard.writes, vec!["uno dos".to_owned()]);
        assert_eq!(editor.text(), "uno dos");
        assert_eq!(editor.selection(), Some(0..7));

        let cut = editor.handle_key(EditorKey::X, ctrl(), &mut clipboard);
        assert!(cut.handled && cut.changed);
        assert_eq!(clipboard.text.as_deref(), Some("uno dos"));
        assert_eq!(editor.text(), "");
        assert_eq!(editor.cursor_byte(), 0);
        assert_eq!(editor.selection(), None);

        let paste = editor.handle_key(EditorKey::V, ctrl(), &mut clipboard);
        assert!(paste.handled && paste.changed);
        assert_eq!(editor.text(), "uno dos");
        assert_eq!(editor.cursor_byte(), 7);
    }

    #[test]
    fn clipboard_failure_never_mutates_the_buffer_or_selection() {
        let mut editor = LyricsEditor::new("abc");
        editor.select_all();
        let mut failing_write = FakeClipboard {
            fail_write: Some("ocupado".into()),
            ..FakeClipboard::default()
        };
        let cut = editor.handle_key(EditorKey::X, ctrl(), &mut failing_write);
        assert!(cut.handled);
        assert!(!cut.changed);
        assert_eq!(editor.text(), "abc");
        assert_eq!(editor.selection(), Some(0..3));
        assert!(cut
            .clipboard_error
            .as_deref()
            .is_some_and(|message| message.contains("ocupado")));

        let mut paste_editor = LyricsEditor::new("abc");
        let mut failing_read = FakeClipboard {
            fail_read: Some("sin texto".into()),
            ..FakeClipboard::default()
        };
        let paste = paste_editor.handle_key(EditorKey::V, ctrl(), &mut failing_read);
        assert!(paste.handled);
        assert!(!paste.changed);
        assert_eq!(paste_editor.text(), "abc");
        assert_eq!(paste_editor.cursor_byte(), 3);
        assert!(paste
            .clipboard_error
            .as_deref()
            .is_some_and(|message| message.contains("sin texto")));
    }

    #[test]
    fn home_end_document_and_vertical_moves_preserve_preferred_column() {
        let mut editor = LyricsEditor::new("abc\ndefgh\nxy");
        editor.move_cursor(Motion::DocumentStart, false);
        assert_eq!(editor.cursor_byte(), 0);
        editor.move_cursor(Motion::End, false);
        assert_eq!(editor.cursor_byte(), 3);
        editor.move_cursor(Motion::Down, false);
        assert_eq!(editor.cursor_byte(), 7);
        editor.move_cursor(Motion::Right, false);
        assert_eq!(editor.cursor_byte(), 8);
        editor.move_cursor(Motion::Up, false);
        assert_eq!(editor.cursor_byte(), 3);
        editor.move_cursor(Motion::Down, false);
        assert_eq!(editor.cursor_byte(), 8);
        editor.move_cursor(Motion::Down, false);
        assert_eq!(editor.cursor_byte(), 12);
        editor.move_cursor(Motion::Up, false);
        assert_eq!(editor.cursor_byte(), 8);
        editor.move_cursor(Motion::Home, false);
        assert_eq!(editor.cursor_byte(), 4);
        editor.move_cursor(Motion::End, false);
        assert_eq!(editor.cursor_byte(), 9);
        editor.move_cursor(Motion::DocumentEnd, false);
        assert_eq!(editor.cursor_byte(), 12);
        editor.move_cursor(Motion::DocumentStart, false);
        assert_eq!(editor.cursor_byte(), 0);

        editor.set_cursor(6);
        assert!(editor.move_cursor(Motion::Home, true));
        assert_eq!(editor.selection(), Some(4..6));
        assert!(editor.move_cursor(Motion::End, true));
        assert_eq!(editor.selection(), Some(6..9));

        let mut vertical = LyricsEditor::new("abcd\nxy");
        vertical.set_cursor(2);
        assert!(vertical.move_cursor(Motion::Down, true));
        assert_eq!(vertical.selection(), Some(2..7));
        assert!(vertical.move_cursor(Motion::Up, true));
        assert_eq!(vertical.selection(), None);
        assert_eq!(vertical.cursor_byte(), 2);
    }

    #[test]
    fn word_motion_skips_whitespace_and_words() {
        let mut editor = LyricsEditor::new("hola  mundo\nfinal");
        editor.move_cursor(Motion::DocumentStart, false);
        assert!(editor.move_cursor(Motion::WordRight, false));
        assert_eq!(editor.cursor_byte(), 4);
        assert!(editor.move_cursor(Motion::WordRight, false));
        assert_eq!(editor.cursor_byte(), 11);
        assert!(editor.move_cursor(Motion::WordLeft, false));
        assert_eq!(editor.cursor_byte(), 6);
        assert!(editor.move_cursor(Motion::WordLeft, false));
        assert_eq!(editor.cursor_byte(), 0);
    }

    #[test]
    fn line_window_tracks_cursor_visibility_and_clamps_scroll() {
        let mut editor = LyricsEditor::with_viewport_rows("0\n1\n2\n3\n4\n5\n6\n7\n8\n9", 4);
        assert_eq!(
            editor.cursor_position(),
            CursorPosition {
                line: 9,
                column: 1,
                byte_in_line: 1,
            }
        );
        assert_eq!(editor.scroll_line(), 6);
        assert_eq!(editor.visible_line_range(), 6..10);
        assert_eq!(
            editor.visible_lines().collect::<Vec<_>>(),
            vec![(6, "6"), (7, "7"), (8, "8"), (9, "9")]
        );
        assert_eq!(editor.cursor_row(), Some(3));

        for _ in 0..4 {
            editor.move_cursor(Motion::Up, false);
        }
        assert_eq!(editor.cursor_position().line, 5);
        assert_eq!(editor.scroll_line(), 5);
        assert_eq!(editor.cursor_row(), Some(0));

        for _ in 0..4 {
            editor.move_cursor(Motion::Down, false);
        }
        assert_eq!(editor.cursor_position().line, 9);
        assert_eq!(editor.scroll_line(), 6);

        assert!(editor.scroll_by(-100));
        assert_eq!(editor.scroll_line(), 0);
        assert_eq!(editor.cursor_row(), None);
        assert!(editor.ensure_cursor_visible());
        assert_eq!(editor.scroll_line(), 6);
        assert!(!editor.set_scroll_line(usize::MAX));
        assert_eq!(editor.scroll_line(), 6);

        editor.set_viewport_rows(0);
        assert_eq!(editor.viewport_rows(), 1);
        assert_eq!(editor.scroll_line(), 9);
        assert_eq!(editor.visible_line_range(), 9..10);
        assert_eq!(editor.cursor_row(), Some(0));
    }

    #[test]
    fn line_helpers_expose_selection_and_caret_offsets_for_drawing() {
        let mut editor = LyricsEditor::new("abc\ndef\nghi");
        assert_eq!(editor.line_count(), 3);
        assert_eq!(editor.line_bounds(0), Some(0..3));
        assert_eq!(editor.line_bounds(1), Some(4..7));
        assert_eq!(editor.line_bounds(2), Some(8..11));
        assert_eq!(editor.line_bounds(3), None);

        editor.set_selection(1, 6);
        assert_eq!(editor.selection(), Some(1..6));
        assert_eq!(editor.line_selection(0), Some(1..3));
        assert_eq!(editor.line_selection(1), Some(0..2));
        assert_eq!(editor.line_selection(2), None);
        assert_eq!(
            editor.cursor_position(),
            CursorPosition {
                line: 1,
                column: 2,
                byte_in_line: 2,
            }
        );
        assert_eq!(editor.line_cursor_byte(1), Some(2));
        assert_eq!(editor.line_cursor_byte(0), None);

        editor.set_selection(3, 4);
        assert_eq!(editor.line_selection(0), None);
        assert_eq!(editor.line_selection(1), None);

        let trailing = LyricsEditor::new("a\n");
        assert_eq!(trailing.line_count(), 2);
        assert_eq!(trailing.line_bounds(1), Some(2..2));
        assert_eq!(
            trailing.visible_lines().collect::<Vec<_>>(),
            vec![(0, "a"), (1, "")]
        );
    }

    #[test]
    fn insertion_normalizes_newlines_and_drops_other_controls() {
        let mut editor = LyricsEditor::new("base\r\nline\rok\0!");
        assert_eq!(editor.text(), "base\nline\nok!");
        assert_eq!(editor.cursor_byte(), editor.text().len());
        let outcome = editor.insert_text(" x\r\ny\tz\0");
        assert!(outcome.changed);
        assert!(!outcome.truncated);
        assert_eq!(editor.text(), "base\nline\nok! x\nyz");
        assert_eq!(editor.cursor_byte(), editor.text().len());
    }

    #[test]
    fn insertion_cap_never_splits_a_grapheme_or_exceeds_the_limit() {
        let mut editor = LyricsEditor::new("a".repeat(MAX_LYRICS_EDITOR_BYTES - 3));
        let outcome = editor.insert_text("e\u{0301}z");
        assert!(outcome.changed);
        assert!(outcome.truncated);
        assert_eq!(editor.len(), MAX_LYRICS_EDITOR_BYTES);
        assert!(editor.text().ends_with("e\u{0301}"));
        assert!(is_grapheme_boundary_at(editor.text(), editor.cursor_byte()));

        let mut full = LyricsEditor::new("a".repeat(MAX_LYRICS_EDITOR_BYTES - 2));
        let outcome = full.insert_text("😀");
        assert!(!outcome.changed);
        assert!(outcome.truncated);
        assert_eq!(full.len(), MAX_LYRICS_EDITOR_BYTES - 2);

        let mut exact = LyricsEditor::new("a".repeat(MAX_LYRICS_EDITOR_BYTES - 2));
        let outcome = exact.insert_text("xy");
        assert!(outcome.changed);
        assert!(!outcome.truncated);
        assert_eq!(exact.len(), MAX_LYRICS_EDITOR_BYTES);
    }

    #[test]
    fn ctrl_enter_and_escape_emit_requests_without_editing_text() {
        let mut editor = LyricsEditor::new("letra");
        let mut clipboard = FakeClipboard::default();

        let save = editor.handle_key(
            EditorKey::Enter,
            EditorModifiers {
                ctrl: true,
                shift: false,
                alt: false,
            },
            &mut clipboard,
        );
        assert_eq!(save.request, EditorRequest::Save);
        assert!(save.handled);
        assert!(!save.changed);
        assert_eq!(editor.text(), "letra");

        let newline =
            editor.handle_key(EditorKey::Enter, EditorModifiers::default(), &mut clipboard);
        assert!(newline.handled && newline.changed);
        assert_eq!(newline.request, EditorRequest::None);
        assert_eq!(editor.text(), "letra\n");

        let cancel = editor.handle_key(
            EditorKey::Escape,
            EditorModifiers::default(),
            &mut clipboard,
        );
        assert_eq!(cancel.request, EditorRequest::Cancel);
        assert!(cancel.handled);
        assert!(!cancel.changed);
        assert_eq!(editor.text(), "letra\n");
    }

    #[test]
    fn modified_home_end_and_arrow_shortcuts_follow_modifier_mapping() {
        let mut editor = LyricsEditor::new("uno\ndos");
        let mut clipboard = FakeClipboard::default();

        let home = editor.handle_key(EditorKey::Home, ctrl(), &mut clipboard);
        assert!(home.handled && home.changed);
        assert_eq!(editor.cursor_byte(), 0);
        let end = editor.handle_key(EditorKey::End, ctrl(), &mut clipboard);
        assert!(end.handled && end.changed);
        assert_eq!(editor.cursor_byte(), 7);
        let home = editor.handle_key(EditorKey::Home, ctrl(), &mut clipboard);
        assert!(home.handled && home.changed);
        assert_eq!(editor.cursor_byte(), 0);

        let select_word = editor.handle_key(EditorKey::ArrowRight, ctrl_shift(), &mut clipboard);
        assert!(select_word.handled && select_word.changed);
        assert_eq!(editor.selection(), Some(0..3));

        let alt_arrow = editor.handle_key(
            EditorKey::ArrowRight,
            EditorModifiers {
                ctrl: false,
                shift: false,
                alt: true,
            },
            &mut clipboard,
        );
        assert!(!alt_arrow.handled);
        assert_eq!(editor.selection(), Some(0..3));
    }

    #[test]
    fn undo_redo_insert_and_new_edits_clear_redo() {
        let mut editor = LyricsEditor::new("hola");
        let mut clipboard = FakeClipboard::default();
        assert!(!editor.can_undo());
        assert!(!editor.can_redo());

        assert!(editor.insert_text(" mundo").changed);
        assert!(editor.can_undo());
        assert!(!editor.can_redo());

        let undo = editor.handle_key(EditorKey::Undo, ctrl(), &mut clipboard);
        assert!(undo.handled && undo.changed);
        assert_eq!(editor.text(), "hola");
        assert_eq!(editor.cursor_byte(), 4);
        assert!(!editor.can_undo());
        assert!(editor.can_redo());

        let redo = editor.handle_key(EditorKey::Undo, ctrl_shift(), &mut clipboard);
        assert!(redo.handled && redo.changed);
        assert_eq!(editor.text(), "hola mundo");
        assert_eq!(editor.cursor_byte(), 10);
        assert!(editor.can_undo());
        assert!(!editor.can_redo());

        assert!(editor.undo());
        let redo_with_y = editor.handle_key(EditorKey::Redo, ctrl(), &mut clipboard);
        assert!(redo_with_y.handled && redo_with_y.changed);
        assert_eq!(editor.text(), "hola mundo");

        assert!(editor.undo());
        assert!(editor.insert_text("!").changed);
        assert_eq!(editor.text(), "hola!");
        assert!(!editor.can_redo());
        let stale_redo = editor.handle_key(EditorKey::Redo, ctrl(), &mut clipboard);
        assert!(stale_redo.handled && !stale_redo.changed);
        assert_eq!(editor.text(), "hola!");

        let mut empty = LyricsEditor::new("");
        let no_undo = empty.handle_key(EditorKey::Undo, ctrl(), &mut clipboard);
        assert!(no_undo.handled && !no_undo.changed);
        assert!(empty.text().is_empty());
    }

    #[test]
    fn undo_restores_deleted_selection_and_scroll_and_redo_reapplies() {
        let mut editor = LyricsEditor::with_viewport_rows("uno\ndos\ntres\ncuatro", 2);
        assert_eq!(editor.scroll_line(), 2);
        assert!(editor.set_selection(13, 19));
        assert_eq!(editor.selected_text(), Some("cuatro"));

        assert_eq!(editor.cut_selection().as_deref(), Some("cuatro"));
        assert_eq!(editor.text(), "uno\ndos\ntres\n");
        assert_eq!(editor.cursor_byte(), 13);
        assert!(!editor.has_selection());

        assert!(editor.undo());
        assert_eq!(editor.text(), "uno\ndos\ntres\ncuatro");
        assert_eq!(editor.cursor_byte(), 19);
        assert_eq!(editor.selection(), Some(13..19));
        assert_eq!(editor.selected_text(), Some("cuatro"));
        assert_eq!(editor.scroll_line(), 2);

        assert!(editor.redo());
        assert_eq!(editor.text(), "uno\ndos\ntres\n");
        assert_eq!(editor.cursor_byte(), 13);
        assert_eq!(editor.selection(), None);
        assert_eq!(editor.undo_stack.len(), 1);
        assert!(editor.can_undo());
        assert!(!editor.can_redo());

        let mut edge = LyricsEditor::new("abc");
        assert!(edge.set_cursor(2));
        assert!(edge.backspace());
        assert_eq!(edge.text(), "ac");
        assert!(edge.undo());
        assert_eq!(edge.text(), "abc");
        assert_eq!(edge.cursor_byte(), 2);
        assert_eq!(edge.cursor_byte(), 2);
        assert!(edge.delete_forward());
        assert_eq!(edge.text(), "ab");
        assert!(edge.undo());
        assert_eq!(edge.text(), "abc");

        let mut paste_editor = LyricsEditor::new("base");
        let mut clipboard = FakeClipboard {
            text: Some("XYZ".into()),
            ..FakeClipboard::default()
        };
        let paste = paste_editor.handle_key(EditorKey::V, ctrl(), &mut clipboard);
        assert!(paste.handled && paste.changed);
        assert_eq!(paste_editor.text(), "baseXYZ");
        assert!(paste_editor.undo());
        assert_eq!(paste_editor.text(), "base");
        assert_eq!(paste_editor.cursor_byte(), 4);
        assert!(paste_editor.redo());
        assert_eq!(paste_editor.text(), "baseXYZ");
        assert_eq!(paste_editor.cursor_byte(), 7);
    }

    #[test]
    fn undo_restores_preferred_column_and_failed_cut_records_nothing() {
        let mut editor = LyricsEditor::new("abcd\nxy\nlong\nend");
        assert!(editor.set_cursor(6));
        assert!(editor.move_cursor(Motion::Down, false));
        assert_eq!(editor.cursor_byte(), 9);
        assert!(editor.insert_text("Z").changed);
        assert_eq!(editor.text(), "abcd\nxy\nlZong\nend");

        let mut selection_editor = LyricsEditor::new("texto");
        let mut clipboard = FakeClipboard {
            fail_write: Some("ocupado".into()),
            ..FakeClipboard::default()
        };
        assert!(selection_editor.select_all());
        let failed_cut = selection_editor.handle_key(EditorKey::X, ctrl(), &mut clipboard);
        assert!(failed_cut.handled && !failed_cut.changed);
        assert_eq!(selection_editor.text(), "texto");
        assert!(!selection_editor.can_undo());

        assert!(editor.undo());
        assert_eq!(editor.text(), "abcd\nxy\nlong\nend");
        assert_eq!(editor.cursor_byte(), 9);
        assert_eq!(editor.selection(), None);
        assert_eq!(editor.preferred_column, Some(1));
        assert!(editor.move_cursor(Motion::Down, false));
        assert_eq!(editor.cursor_byte(), 14);

        assert!(editor.redo());
        assert_eq!(editor.text(), "abcd\nxy\nlZong\nend");
        assert_eq!(editor.cursor_byte(), 10);
        assert_eq!(editor.preferred_column, None);
    }

    #[test]
    fn history_keeps_only_the_latest_hundred_steps_and_bounds_memory() {
        let mut editor = LyricsEditor::new("");
        for _ in 0..105 {
            assert!(editor.insert_text("a").changed);
        }
        assert_eq!(editor.len(), 105);

        let mut undone = 0usize;
        while editor.undo() {
            undone += 1;
        }
        assert_eq!(undone, 100);
        assert_eq!(editor.len(), 5);
        assert!(!editor.can_undo());
        assert!(editor.can_redo());

        let mut redone = 0usize;
        while editor.redo() {
            redone += 1;
        }
        assert_eq!(redone, 100);
        assert_eq!(editor.len(), 105);
        assert!(!editor.can_redo());

        let base = MAX_LYRICS_EDITOR_BYTES - 8;
        let mut large = LyricsEditor::new("x".repeat(base));
        for _ in 0..4 {
            assert!(large.insert_text("a").changed);
        }
        let bytes = large
            .undo_stack
            .iter()
            .map(|entry| entry.text.len())
            .sum::<usize>();
        assert!(bytes <= MAX_HISTORY_BYTES);
        assert!(large.undo_stack.len() < 3);
        assert!(large.undo());
        assert!(large.can_redo());
    }

    #[test]
    fn dirty_tracks_original_text_and_clears_when_text_returns() {
        let mut editor = LyricsEditor::new("uno\r\ndos");
        assert_eq!(editor.text(), "uno\ndos");
        assert_eq!(editor.original_text(), "uno\ndos");
        assert!(!editor.dirty());

        assert!(editor.insert_text("!").changed);
        assert!(editor.dirty());
        assert!(editor.backspace());
        assert!(!editor.dirty());

        assert!(editor.insert_text("x").changed);
        assert!(editor.dirty());
        assert!(editor.undo());
        assert!(!editor.dirty());
        assert!(editor.redo());
        assert!(editor.dirty());
        assert!(editor.undo());
        assert!(!editor.dirty());

        editor.select_all();
        assert!(editor.insert_text("uno\ndos").changed);
        assert!(!editor.dirty());

        assert!(editor.insert_text("!").changed);
        assert!(editor.mark_saved());
        assert!(!editor.dirty());
        assert_eq!(editor.original_text(), "uno\ndos!");
        assert!(!editor.mark_saved());
        assert!(editor.undo());
        assert_eq!(editor.text(), "uno\ndos");
        assert!(editor.dirty());
    }

    #[test]
    fn save_validation_accepts_plain_and_valid_lrc_and_types_rejections() {
        assert_eq!(
            validate_lyrics_for_save(" \n\t"),
            Err(LyricsValidationError::Empty)
        );
        assert_eq!(
            validate_lyrics_for_save("\u{feff}"),
            Err(LyricsValidationError::Empty)
        );
        let huge = "x".repeat(MAX_LYRICS_EDITOR_BYTES + 1);
        assert_eq!(
            validate_lyrics_for_save(&huge),
            Err(LyricsValidationError::TooLarge {
                bytes: MAX_LYRICS_EDITOR_BYTES + 1,
                max_bytes: MAX_LYRICS_EDITOR_BYTES,
            })
        );

        let plain = "Primera línea\n\n[Coro] sin tiempos\nAcentos: ñ y símbolos";
        assert_eq!(validate_lyrics_for_save(plain), Ok(()));

        let synced = concat!(
            "\u{feff}[ar:Artista]\n",
            "[offset:500]\n",
            "[00:01.00]Hola\n",
            "[00:02.5][00:04.000]Mundo\n",
            "[00:05:20]<00:05.20>Fin",
        );
        assert_eq!(validate_lyrics_for_save(synced), Ok(()));
        assert_eq!(
            validate_lyrics_for_save("[00:01.00]Uno\n[00:01.00]Dos"),
            Ok(())
        );

        assert_eq!(
            validate_lyrics_for_save("[00:01.00]Bien\n[00:1x.00]Mal"),
            Err(LyricsValidationError::MalformedTimestamp { line: 2 })
        );
        assert_eq!(
            validate_lyrics_for_save("[00:01.00 Sin cerrar"),
            Err(LyricsValidationError::MalformedTimestamp { line: 1 })
        );
        assert_eq!(
            validate_lyrics_for_save("[00:60.00]Fuera de rango"),
            Err(LyricsValidationError::MalformedTimestamp { line: 1 })
        );
        assert_eq!(
            validate_lyrics_for_save("[00:02.00]Dos\n[00:01.00]Uno"),
            Err(LyricsValidationError::OutOfOrderTimestamps {
                line: 2,
                previous_ms: 2_000,
                time_ms: 1_000,
            })
        );
        assert_eq!(
            validate_lyrics_for_save("[00:05.00][00:04.00]Coro"),
            Err(LyricsValidationError::OutOfOrderTimestamps {
                line: 1,
                previous_ms: 5_000,
                time_ms: 4_000,
            })
        );

        let malformed = LyricsValidationError::MalformedTimestamp { line: 3 };
        assert!(malformed.to_string().contains("línea 3"));
        assert!(malformed.to_string().contains("[mm:ss.xx]"));
        let out_of_order = LyricsValidationError::OutOfOrderTimestamps {
            line: 2,
            previous_ms: 2_000,
            time_ms: 1_000,
        };
        assert!(out_of_order.to_string().contains("crecientes"));
    }

    #[test]
    fn failed_save_validation_keeps_draft_and_history_untouched() {
        let mut editor = LyricsEditor::new("[00:01.00]Uno");
        assert!(editor.insert_text("\n[00:00.50]Dos").changed);
        let before = editor.text().to_owned();
        let cursor = editor.cursor_byte();

        assert!(matches!(
            editor.validate_for_save(),
            Err(LyricsValidationError::OutOfOrderTimestamps { line: 2, .. })
        ));
        assert_eq!(editor.text(), before);
        assert_eq!(editor.cursor_byte(), cursor);
        assert!(editor.dirty());
        assert!(editor.undo());
        assert_eq!(editor.text(), "[00:01.00]Uno");
        assert!(!editor.dirty());
    }

    #[test]
    fn export_copy_returns_text_and_safe_filename_without_mutating_editor() {
        let mut editor = LyricsEditor::new("Primera línea");
        assert!(editor.insert_text("\nSegunda [Coro]").changed);
        let before = editor.text().to_owned();

        let copy = editor.export_copy("../../AC/DC: temas*?");
        assert_eq!(copy.text, before);
        assert_eq!(copy.suggested_file_name, "AC DC temas.lrc");
        assert!(!copy
            .suggested_file_name
            .contains(['/', '\\', '<', '>', ':', '"', '|', '?', '*']));
        assert!(!copy.suggested_file_name.contains(".."));
        assert_eq!(editor.text(), before);
        assert!(editor.dirty());
        assert!(editor.can_undo());

        assert_eq!(suggested_lyrics_export_filename("  ...  "), "letra.lrc");
        assert_eq!(suggested_lyrics_export_filename("CON"), "_CON.lrc");
        assert_eq!(suggested_lyrics_export_filename("com9"), "_com9.lrc");
        assert_eq!(
            suggested_lyrics_export_filename("Canción\nsegura"),
            "Canción segura.lrc"
        );
        let long = suggested_lyrics_export_filename(&"á".repeat(200));
        let long_stem = long.strip_suffix(".lrc").unwrap();
        assert_eq!(long_stem.chars().count(), MAX_EXPORT_STEM_CHARS);
        assert!(!long_stem.contains(['/', '\\', '<', '>', ':', '"', '|', '?', '*', '.']));
    }
}
