package io.ciacco.app.ui.theme

import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AccentTest {
    @Test
    fun allSwatchesAndExtremeCoverColorsAreReadableInBothThemes() {
        val colors = CiaccoAccents.choices.map { checkNotNull(parseAccent(it)) } +
            listOf(Color.Black, Color.White, Color.Transparent, Color(0xFF777777), Color(0x40FFDD00))
        for (dark in listOf(false, true)) {
            val surfaces = if (dark) {
                listOf(CiaccoColors.DarkBg, CiaccoColors.DarkElevated, CiaccoColors.DarkHighest)
            } else {
                listOf(CiaccoColors.LightBg, CiaccoColors.LightElevated, CiaccoColors.LightHighest)
            }
            for (source in colors) {
                val accent = readableAccent(source, dark)
                assertEquals(1f, accent.alpha, 0.001f)
                for (surface in surfaces) {
                    assertTrue("$source on $surface", contrastRatio(accent, surface) >= 4.5f)
                }
                assertTrue("Button on $accent", contrastRatio(onColorFor(accent), accent) >= 4.5f)
            }
        }
    }

    @Test
    fun keepsAlreadyReadableColorsAndBrandDefaults() {
        assertEquals(CiaccoColors.DarkDefaultAccent, readableAccent(CiaccoColors.DarkDefaultAccent, true))
        assertEquals(CiaccoColors.LightDefaultAccent, readableAccent(CiaccoColors.LightDefaultAccent, false))
        val mint = Color(0xFF10B981)
        assertEquals(mint, readableAccent(mint, true))
    }
}
