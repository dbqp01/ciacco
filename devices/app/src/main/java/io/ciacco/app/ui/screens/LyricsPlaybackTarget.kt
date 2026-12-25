package io.ciacco.app.ui.screens

import io.ciacco.app.core.LyricsResult
import io.ciacco.app.core.PluginLyricDocumentUi

/** Keep provider timing as supplied; never create a local LRC or mark it aligned. */
internal fun PluginLyricDocumentUi.asLyricsResult(): LyricsResult = LyricsResult(
    source = "plugin",
    text = text,
    isSynced = isSynced,
    lines = lines,
    savedLrcPath = null,
    hasWordTiming = hasWordTiming,
    alignmentQuality = null,
    createdLyrics = false,
)
