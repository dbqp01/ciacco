package io.ciacco.app.update

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import io.ciacco.app.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

data class UpdateInfo(
    val version: String,
    val tag: String,
    val notes: String,
    val apkUrl: String,
    val sizeBytes: Long?,
)

/** GitHub-channel APK updater: check, download through FileProvider, hand off to the installer. */
class GithubUpdater(private val context: Context) {
    fun isSupported(): Boolean =
        BuildConfig.FLAVOR == "github" && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O

    suspend fun check(currentVersion: String = BuildConfig.VERSION_NAME): Result<UpdateInfo?> =
        withContext(Dispatchers.IO) {
            runCatching {
                val connection = (URL(API_URL).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 15_000
                    readTimeout = 20_000
                    setRequestProperty("Accept", "application/vnd.github+json")
                    setRequestProperty("User-Agent", "Ciacco-Android/${BuildConfig.VERSION_NAME}")
                }
                try {
                    if (connection.responseCode !in 200..299) return@runCatching null
                    val body = connection.inputStream.bufferedReader().use { it.readText() }
                    parseRelease(JSONObject(body), currentVersion)
                } finally {
                    connection.disconnect()
                }
            }
        }

    suspend fun download(
        info: UpdateInfo,
        onProgress: (downloaded: Long, total: Long) -> Unit = { _, _ -> },
    ): Result<File> = withContext(Dispatchers.IO) {
        runCatching {
            val dir = File(context.cacheDir, "updates").apply { mkdirs() }
            val target = File(dir, "ciacco-${info.version}-arm64.apk")
            val temp = File(dir, "${target.name}.part")
            temp.delete()
            val connection = (URL(info.apkUrl).openConnection() as HttpURLConnection).apply {
                connectTimeout = 20_000
                readTimeout = 60_000
                instanceFollowRedirects = true
                setRequestProperty("User-Agent", "Ciacco-Android/${BuildConfig.VERSION_NAME}")
            }
            try {
                if (connection.responseCode !in 200..299) {
                    error("Descarga falló (${connection.responseCode})")
                }
                val total = info.sizeBytes ?: connection.contentLengthLong.takeIf { it > 0 } ?: 0L
                var copied = 0L
                var lastReport = 0L
                connection.inputStream.use { input ->
                    temp.outputStream().buffered().use { output ->
                        val buffer = ByteArray(64 * 1024)
                        while (true) {
                            val read = input.read(buffer)
                            if (read < 0) break
                            output.write(buffer, 0, read)
                            copied += read
                            if (copied - lastReport >= 256 * 1024) {
                                lastReport = copied
                                onProgress(copied, total)
                            }
                        }
                    }
                }
                if (copied <= 0) error("El APK descargado está vacío")
                if (!temp.renameTo(target)) {
                    temp.copyTo(target, overwrite = true)
                    temp.delete()
                }
                target
            } finally {
                connection.disconnect()
            }
        }
    }

    fun canInstall(): Boolean =
        canInstallPackages() && (Build.VERSION.SDK_INT < Build.VERSION_CODES.O ||
            context.packageManager.canRequestPackageInstalls())

    fun openInstallPermissionSettings() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val intent = Intent(
            Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
            Uri.parse("package:${context.packageName}"),
        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
    }

    fun install(apk: File): Result<Unit> = runCatching {
        check(canInstallPackages()) { "Esta edición no instala APKs fuera de la tienda" }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            !context.packageManager.canRequestPackageInstalls()
        ) {
            error("Concede a Ciacco el permiso para instalar apps desconocidas")
        }
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            apk,
        )
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
    }

    private fun canInstallPackages(): Boolean =
        BuildConfig.FLAVOR == "github" &&
            context.packageManager.checkPermission(
                android.Manifest.permission.REQUEST_INSTALL_PACKAGES,
                context.packageName,
            ) == android.content.pm.PackageManager.PERMISSION_GRANTED

    companion object {
        private const val API_URL =
            "https://api.github.com/repos/${BuildConfig.UPDATE_REPO}/releases/latest"

        fun parseRelease(root: JSONObject, currentVersion: String): UpdateInfo? {
            if (root.optBoolean("draft") || root.optBoolean("prerelease")) return null
            val tag = root.optString("tag_name")
            if (tag.isBlank()) return null
            if (!isNewer(stripV(tag), currentVersion)) return null
            val assets = root.optJSONArray("assets") ?: return null
            var best: JSONObject? = null
            for (i in 0 until assets.length()) {
                val asset = assets.optJSONObject(i) ?: continue
                val name = asset.optString("name").lowercase()
                if (!name.endsWith(".apk")) continue
                if (name.contains("arm64") || name.contains("aarch64")) {
                    best = asset
                    break
                }
                if (best == null) best = asset
            }
            val asset = best ?: return null
            val url = asset.optString("browser_download_url")
            if (url.isBlank()) return null
            return UpdateInfo(
                version = stripV(tag),
                tag = tag,
                notes = root.optString("body").trim(),
                apkUrl = url,
                sizeBytes = asset.optLong("size").takeIf { it > 0 },
            )
        }

        fun isNewer(remote: String, current: String): Boolean {
            val remoteParts = versionParts(remote)
            val currentParts = versionParts(current)
            val size = maxOf(remoteParts.size, currentParts.size)
            for (index in 0 until size) {
                val r = remoteParts.getOrElse(index) { 0 }
                val c = currentParts.getOrElse(index) { 0 }
                if (r != c) return r > c
            }
            return false
        }

        private fun versionParts(version: String): List<Int> =
            Regex("\\d+").findAll(version).map { it.value.toIntOrNull() ?: 0 }.take(3).toList()

        private fun stripV(tag: String): String = tag.trim().removePrefix("v").removePrefix("V")
    }
}
