package io.ciacco.app.ui

import io.ciacco.app.core.parseQueue
import io.ciacco.app.core.queueSelectionCommand
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class QueueSelectionTest {
    private val rows = parseQueue(
        """[{"trackId":7,"entryId":"first"},{"trackId":7,"entryId":"repeat"},{"trackId":9}]""",
    )

    @Test
    fun selectsTheOccurrenceRatherThanRebuildingFromTrackIds() {
        val command = checkNotNull(queueSelectionCommand(rows, 1, rows[1].entryId))
        assertEquals("play_queue_index", command.getString("kind"))
        assertEquals(1, command.getInt("index"))
        assertEquals("repeat", command.getString("entry_id"))
    }

    @Test
    fun rejectsStaleRemovedAndUnidentifiedRows() {
        assertNull(queueSelectionCommand(rows, -1, "first"))
        assertNull(queueSelectionCommand(rows, rows.size, "repeat"))
        assertNull(queueSelectionCommand(rows.drop(1), 0, "first"))
        assertNull(queueSelectionCommand(rows, 2, rows[2].entryId))
        assertNull(queueSelectionCommand(rows, 0, ""))
        assertNull(parseQueue("""[{"trackId":7,"entryId":" "}]""").single().entryId)
    }
}
