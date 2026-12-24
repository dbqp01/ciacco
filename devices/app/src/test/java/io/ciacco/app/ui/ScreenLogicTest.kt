package io.ciacco.app.ui

import io.ciacco.app.core.Album
import io.ciacco.app.core.LyricWord
import io.ciacco.app.core.LyricsLine
import io.ciacco.app.core.LyricsResult
import io.ciacco.app.core.PluginInfoUi
import io.ciacco.app.core.QueueItem
import io.ciacco.app.core.Track
import io.ciacco.app.core.YtmSidecarStatus
import io.ciacco.app.ui.screens.EQ_PRESETS
import io.ciacco.app.ui.screens.LibrarySortMode
import io.ciacco.app.ui.screens.LyricTimeline
import io.ciacco.app.ui.screens.SearchFilterKind
import io.ciacco.app.ui.screens.availableSearchFilters
import io.ciacco.app.ui.screens.bundledYtmStatusLabel
import io.ciacco.app.ui.screens.extractDominantHexPalette
import io.ciacco.app.ui.screens.filterAlbums
import io.ciacco.app.ui.screens.filterAndSortTracks
import io.ciacco.app.ui.screens.foldKey
import io.ciacco.app.ui.screens.formatBytes
import io.ciacco.app.ui.screens.formatClockTime
import io.ciacco.app.ui.screens.formatLrcTimestamp
import io.ciacco.app.ui.screens.formatSubscriberCount
import io.ciacco.app.ui.screens.insertLrcTimestampLine
import io.ciacco.app.ui.screens.isBundledYtm
import io.ciacco.app.ui.screens.lyricVeilRadius
import io.ciacco.app.ui.screens.moveListItem
import io.ciacco.app.ui.screens.needsSpaceBetweenWords
import io.ciacco.app.ui.screens.parseClockTime
import io.ciacco.app.ui.screens.parsePairingPayload
import io.ciacco.app.ui.screens.pluralAlbums
import io.ciacco.app.ui.screens.pluralArtists
import io.ciacco.app.ui.screens.pluralLocalTracks
import io.ciacco.app.ui.screens.pluralTracks
import io.ciacco.app.ui.screens.reconstructLrc
import io.ciacco.app.ui.screens.resolveActiveSearchFilter
import io.ciacco.app.ui.screens.resolveArtistAvatar
import io.ciacco.app.ui.screens.searchablePluginsWithBundledYtm
import io.ciacco.app.ui.screens.summarizeQueueOrigin
import io.ciacco.app.ui.screens.trackQualityBadge
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ScreenLogicTest {
    private fun track(
        id: Long,
        title: String,
        artist: String = "Artist",
        album: String = "Album",
        love: Int = 0,
        playCount: Int = 0,
        dateAdded: Long = 0L,
        year: Int = 2020,
        lossless: Boolean = false,
        mime: String = "audio/mpeg",
        bitRate: Int = 256,
    ) = Track(
        id = id,
        path = "/Music/$id.mp3",
        fileName = "$id.mp3",
        title = title,
        artists = listOf(artist),
        albumTitle = album,
        albumArtists = listOf(artist),
        albumKey = "key-$album",
        genres = listOf("Electronic"),
        trackNumber = id.toInt(),
        trackCount = 10,
        discNumber = 1,
        discCount = 1,
        durationMs = 180_000L,
        year = year,
        bitRate = bitRate,
        sampleRate = 44_100,
        fileSize = 5_000_000L,
        mimeType = mime,
        rating = 0,
        love = love,
        playCount = playCount,
        skipCount = 0,
        dateAdded = dateAdded,
        dateLastPlayed = 0L,
        hasLyrics = false,
        artworkId = null,
        lossless = lossless,
    )

    private fun plugin(id: String, name: String, enabled: Boolean, caps: List<String>) = PluginInfoUi(
        id = id,
        name = name,
        version = "1.0.0",
        runtime = "js",
        capabilities = caps,
        allowedDomains = emptyList(),
        allowLocalhost = false,
        configSchema = emptyList(),
        enabled = enabled,
        config = JSONObject(),
        installedAt = 0L,
    )

    @Test
    fun formattingHelpers() {
        assertEquals("0 B", formatBytes(0L))
        assertEquals("512 B", formatBytes(512L))
        assertEquals("2.0 KB", formatBytes(2048L))
        assertEquals("1.5 MB", formatBytes((1.5 * 1024 * 1024).toLong()))
        assertEquals("1.2 M", formatSubscriberCount(1_200_000L))
        assertEquals("4.5 mil", formatSubscriberCount(4_500L))
        assertNull(formatSubscriberCount(0L))
        assertEquals("04:05", formatClockTime(4, 5))
        assertEquals(23 to 59, parseClockTime("23:59"))
        assertNull(parseClockTime("25:00"))
        assertEquals("FLAC", trackQualityBadge(track(1, "A", lossless = true)))
        assertEquals("320k", trackQualityBadge(track(2, "B", bitRate = 320)))
        assertNull(trackQualityBadge(track(3, "C", bitRate = 192)))
        assertEquals("1 pista", pluralTracks(1))
        assertEquals("4 pistas", pluralTracks(4))
        assertEquals("1 álbum", pluralAlbums(1))
        assertEquals("2 álbumes", pluralAlbums(2))
        assertEquals("1 artista", pluralArtists(1))
        assertEquals("3 artistas", pluralArtists(3))
        assertEquals("1 local", pluralLocalTracks(1))
        assertEquals("5 locales", pluralLocalTracks(5))
    }

    @Test
    fun searchFiltersHideRemotePluginsWhenOffline() {
        val plugins = listOf(
            plugin("radio", "Radio", enabled = true, caps = listOf("search", "stream")),
            plugin("disabled", "Disabled", enabled = false, caps = listOf("search")),
            plugin("lyrics", "LyricsOnly", enabled = true, caps = listOf("lyrics")),
        )
        val offline = availableSearchFilters(online = false, plugins = plugins)
        assertTrue(offline.none { it.isRemote })
        assertEquals(SearchFilterKind.ALL.id, resolveActiveSearchFilter("plugin:radio", offline))

        val online = availableSearchFilters(online = true, plugins = plugins)
        assertEquals(1, online.count { it.isRemote })
        assertEquals("plugin:radio", online.first { it.isRemote }.id)
        assertEquals("plugin:radio", resolveActiveSearchFilter("plugin:radio", online))
    }

    @Test
    fun packagedYtmIdentityAndStatusNeverMislabelLegacyPlugins() {
        assertTrue(isBundledYtm("yt-music", available = true))
        assertFalse(isBundledYtm("yt-music", available = false))
        assertFalse(isBundledYtm("ytm-bridge", available = true))
        assertFalse(isBundledYtm("another-service", available = true))
        assertEquals("Desactivado", bundledYtmStatusLabel(false, true, YtmSidecarStatus.Ready))
        assertEquals("En espera de Internet", bundledYtmStatusLabel(true, false, YtmSidecarStatus.Idle))
        assertEquals("Iniciando servicio local...", bundledYtmStatusLabel(true, true, YtmSidecarStatus.Starting))
        assertEquals("Servicio no disponible", bundledYtmStatusLabel(true, true, YtmSidecarStatus.Unavailable))
        assertEquals("Activo", bundledYtmStatusLabel(true, true, YtmSidecarStatus.Ready))
    }

    @Test
    fun searchExposesPackagedYtmOnlyAfterSuccessfulStartup() {
        val plugins = listOf(
            plugin("yt-music", "YouTube Music", enabled = true, caps = listOf("search", "stream")),
            plugin("radio", "Radio", enabled = true, caps = listOf("search")),
        )
        fun ids(available: Boolean, enabled: Boolean, status: YtmSidecarStatus, online: Boolean = true) =
            availableSearchFilters(
                online,
                searchablePluginsWithBundledYtm(plugins, available, enabled, status),
            ).filter { it.isRemote }.map { it.pluginId }

        assertEquals(listOf("radio"), ids(true, true, YtmSidecarStatus.Starting))
        assertEquals(listOf("radio"), ids(true, true, YtmSidecarStatus.Unavailable))
        assertEquals(listOf("radio"), ids(true, false, YtmSidecarStatus.Ready))
        assertEquals(listOf("yt-music", "radio"), ids(true, true, YtmSidecarStatus.Ready))
        assertEquals(emptyList<String>(), ids(true, true, YtmSidecarStatus.Ready, online = false))
        assertEquals(listOf("yt-music", "radio"), ids(false, false, YtmSidecarStatus.Idle))
    }

    @Test
    fun libraryFilteringAndSorting() {
        val list = listOf(
            track(1, "Zebra", love = 1, playCount = 2, dateAdded = 100L),
            track(2, "Alpha", love = 0, playCount = 10, dateAdded = 200L),
            track(3, "Middle", love = 1, playCount = 5, dateAdded = 300L),
        )
        assertEquals(listOf(2L, 3L, 1L), filterAndSortTracks(list, "", false, LibrarySortMode.TITLE).map { it.id })
        assertEquals(listOf(3L, 1L), filterAndSortTracks(list, "", true, LibrarySortMode.TITLE).map { it.id })
        assertEquals(listOf(2L, 3L, 1L), filterAndSortTracks(list, "", false, LibrarySortMode.PLAYS).map { it.id })
        assertEquals(listOf(3L, 2L, 1L), filterAndSortTracks(list, "", false, LibrarySortMode.RECENT).map { it.id })
        assertEquals(listOf(2L), filterAndSortTracks(list, "alp", false, LibrarySortMode.TITLE).map { it.id })

        val albums = listOf(
            Album("k1", "Beta", listOf("A"), listOf("A"), 2019, emptyList(), 5, 1000L, 10L, null),
            Album("k2", "Alpha", listOf("B"), listOf("B"), 2024, emptyList(), 8, 2000L, 20L, null),
        )
        assertEquals(listOf("k2", "k1"), filterAlbums(albums, "", LibrarySortMode.YEAR).map { it.albumKey })
        assertEquals("merida", foldKey("Mérida"))
        val (_, photo) = resolveArtistAvatar("Mérida", null, mapOf("merida" to "https://img/merida.jpg"))
        assertEquals("https://img/merida.jpg", photo)
    }

    @Test
    fun lyricsTimelineVeilAndLrc() {
        val lines = listOf(
            LyricsLine(1000L, "First", emptyList()),
            LyricsLine(5000L, "Duplicate", emptyList()),
            LyricsLine(5000L, "Duplicate last", emptyList()),
            LyricsLine(9000L, "End", emptyList()),
        )
        val timeline = LyricTimeline(lines)
        assertEquals(-1, timeline.activeAt(500L))
        assertEquals(0, timeline.activeAt(1000L))
        assertEquals(2, timeline.activeAt(5000L))
        assertEquals(3, timeline.activeAt(12000L))

        assertEquals(0f, lyricVeilRadius(2, 2, true))
        assertTrue(lyricVeilRadius(1, 2, true) > 0f)
        assertEquals(0f, lyricVeilRadius(1, 2, false))

        assertTrue(needsSpaceBetweenWords("hello", "world"))
        assertFalse(needsSpaceBetweenWords("hello", ","))
        assertFalse(needsSpaceBetweenWords("あ", "い"))

        val synced = LyricsResult("lrc", "", true, lines.take(2), null, false, null, false)
        assertEquals("[00:01.00]First\n[00:05.00]Duplicate", reconstructLrc(synced))
        assertEquals("[01:02.34]", formatLrcTimestamp(62_340L))
        assertEquals("line1\n[00:10.00]", insertLrcTimestampLine("line1", 10_000L))
        assertNotNull(LyricWord(0L, 500L, "hi"))
    }

    @Test
    fun queueOriginAndReorder() {
        val local = QueueItem(1, "/a", "A", "Art", "Alb", 1000, null, "e1", autoAdded = false)
        val autoLocal = QueueItem(2, "/b", "B", "Art", "Alb", 1000, null, "e2", autoAdded = true)
        val autoRemote = QueueItem(3, "plugin://r/3", "C", "Art", "Alb", 1000, null, "e3", autoAdded = true)

        assertEquals("Radio automática activa", summarizeQueueOrigin(listOf(local), true).label)
        assertNull(summarizeQueueOrigin(listOf(local), false).label)
        assertEquals("Automático · Biblioteca local", summarizeQueueOrigin(listOf(local, autoLocal), true).label)
        assertEquals("Automático · Streaming", summarizeQueueOrigin(listOf(local, autoRemote), true).label)
        assertEquals("Automático · Mix híbrido", summarizeQueueOrigin(listOf(autoLocal, autoRemote), true).label)
        assertEquals(listOf("b", "c", "a"), moveListItem(listOf("a", "b", "c"), 0, 2))
    }

    @Test
    fun qrPayloadAndEqPresets() {
        val json = """{"pairingUrl":"http://192.168.1.5:47823","token":"abc"}"""
        assertEquals("http://192.168.1.5:47823" to "abc", parsePairingPayload(json))
        assertEquals("ciacco-sync://192.168.1.5:47823?v=5" to null, parsePairingPayload("ciacco-sync://192.168.1.5:47823?v=5"))
        assertNull(parsePairingPayload("not a qr"))
        assertEquals(7, EQ_PRESETS.size)
        assertTrue(EQ_PRESETS.all { it.bands.size == 10 })
    }

    @Test
    fun extractAlbumPaletteHandlesChromaticAndNeutralArt() {
        // Pure neutral / grayscale / black / white returns null so UI stays neutral.
        val grayscale = IntArray(64) { i ->
            val v = (i * 4).coerceAtMost(255)
            (0xFF shl 24) or (v shl 16) or (v shl 8) or v
        }
        assertNull(extractDominantHexPalette(grayscale))

        // Dominant teal + secondary coral + ignored black border pixels.
        val vivid = IntArray(100) { i ->
            when {
                i < 20 -> 0xFF000000.toInt()
                i < 70 -> 0xFF14B8A6.toInt()
                else -> 0xFFFF5A5F.toInt()
            }
        }
        val palette = extractDominantHexPalette(vivid)
        assertNotNull(palette)
        assertTrue(palette!!.first.startsWith("#"))
        assertNotNull(palette.second)
    }
}
