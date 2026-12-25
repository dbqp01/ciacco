package io.ciacco.app.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class HybridDetailTest {
    @Test fun sourceIdentityAndPartialCoverageRemainSeparate() {
        val source = { provider: String ->
            """{"providerId":"$provider","providerName":"$provider","remoteArtistId":"same",
                "status":"fresh","detail":{"artist":{"remoteId":"same","name":"Synthetic"},
                "tracks":[{"remoteId":"same-track","title":"Fixture"}],"albums":[{"remoteId":"same-album","title":"Fixture"}]},
                "localTrackIds":{"same-track":7},"fromCache":false,"albumsIncomplete":true,
                "tracksCoverage":"published","tracksIncomplete":true,"tracksNextPage":1,"loadingPage":false}"""
        }
        val snapshot = parseHybridArtistSnapshot(
            """{"revision":2,"local":{"tracks":[{"id":7,"title":"Local"}],"albums":[],"genres":[]},
               "sources":[${source("fixture-a")},${source("fixture-b")}],"infoLoading":false,
               "online":true,"finished":true,"saved":false}"""
        )
        assertEquals(2UL, snapshot.revision)
        assertEquals(listOf("fixture-a", "fixture-b"), snapshot.sources.map { it.providerId })
        assertTrue(snapshot.sources.all { it.albumsIncomplete && it.tracksIncomplete })
        assertEquals(1, snapshot.sources[1].tracksNextPage)
        assertEquals(7L, snapshot.sources[0].localTrackIds["same-track"])
    }

    @Test fun albumCopiesStayAlignedToRepeatedRemoteOccurrences() {
        val album = parseHybridRemoteAlbum(
            """{"album":{"remoteId":"album","title":"Synthetic"},"tracks":[{"remoteId":"same","title":"First"},
               {"remoteId":"other","title":"Not local"},{"remoteId":"same","title":"Repeated"}],
               "incomplete":true,"nextPage":3,"localTracks":[{"id":7,"title":"Local"},null,{"id":7,"title":"Local"}]}"""
        )
        assertTrue(album.detail.incomplete)
        assertEquals(3, album.detail.nextPage)
        assertEquals(7L, album.localTracks[0]?.id)
        assertNull(album.localTracks[1])
        assertEquals(7L, album.localTracks[2]?.id)
        assertEquals(listOf(7L, 7L), parseCertifiedAlbumCopies("""[{"id":7},{"id":7}]""").map { it.id })
    }
}
