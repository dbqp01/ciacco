package io.ciacco.app.update

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GithubUpdaterTest {
    @Test
    fun versionComparisonHandlesTagsAndSuffixes() {
        assertTrue(GithubUpdater.isNewer("5.0.1", "5.0.0"))
        assertTrue(GithubUpdater.isNewer("v4.6.10", "4.6.9"))
        assertFalse(GithubUpdater.isNewer("5.0.0", "5.0.0-alpha.2"))
        assertFalse(GithubUpdater.isNewer("4.6.2", "4.6.2"))
    }

    @Test
    fun picksArm64AssetAndSkipsPrereleases() {
        val release = JSONObject(
            """
            {
              "tag_name": "v5.1.0",
              "body": "notas",
              "prerelease": false,
              "assets": [
                {"name": "ciacco-x86_64.apk", "browser_download_url": "https://e/x.apk", "size": 1},
                {"name": "ciacco-arm64.apk", "browser_download_url": "https://e/a.apk", "size": 2}
              ]
            }
            """.trimIndent(),
        )
        val info = GithubUpdater.parseRelease(release, "5.0.0")
        assertEquals("https://e/a.apk", info?.apkUrl)
        assertEquals("5.1.0", info?.version)

        release.put("prerelease", true)
        assertNull(GithubUpdater.parseRelease(release, "5.0.0"))
    }
}
