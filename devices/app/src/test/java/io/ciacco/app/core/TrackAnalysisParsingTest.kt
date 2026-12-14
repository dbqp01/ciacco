package io.ciacco.app.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TrackAnalysisParsingTest {
    @Test
    fun parsesCamelCaseAnalysis() {
        val analysis = parseTrackAnalysis(
            """{"bpm":92.5,"key":"A minor","energy":0.4,"valence":0.3,"arousal":0.6,
                "moodLabel":"melancólico","moodSource":"dsp","moodConfidence":0.42,
                "tags":["calm","night"],"analyzedAt":7}""",
        )
        assertEquals(92.5f, analysis!!.bpm, 0.001f)
        assertEquals("A minor", analysis.key)
        assertEquals("melancólico", analysis.moodLabel)
        assertEquals(listOf("calm", "night"), analysis.tags)
    }

    @Test
    fun missingAnalysisIsNull() {
        assertNull(parseTrackAnalysis("null"))
        assertNull(parseTrackAnalysis(""))
    }
}
