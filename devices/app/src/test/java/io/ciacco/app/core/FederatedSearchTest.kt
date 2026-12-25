package io.ciacco.app.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class FederatedSearchTest {
    @Test
    fun sourceScopedResultsKeepPaginationAndPendingState() {
        val page = parseFederatedSearch("""
            {"done":false,"providers":[
              {"providerId":"a","providerName":"A","status":"ready","nextPage":3,
               "truncated":false,"items":[{"kind":"track","remoteId":"same","title":"Fixture"}]},
              {"providerId":"b","providerName":"B","status":"pending","nextPage":null,"items":[]}
            ]}
        """.trimIndent())
        assertFalse(page.done)
        assertEquals(listOf("a", "b"), page.providers.map { it.providerId })
        assertEquals("same", page.providers.first().items.single().remoteId)
        assertEquals(3, page.providers.first().nextPage)
        assertEquals("pending", page.providers.last().status)
        assertNull(page.providers.last().nextPage)
    }
}
