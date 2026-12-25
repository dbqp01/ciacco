package io.ciacco.app.core

import android.content.Context
import android.os.SystemClock
import android.system.Os
import android.util.Log
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.Proxy
import java.net.URL
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.util.UUID
import java.util.concurrent.TimeUnit

/** Intent is separate from transient service state; a failed startup is retryable. */
enum class YtmSidecarStatus { Idle, Starting, Ready, Unavailable }

/** Never put this object or its token in UI state, logs, preferences, or core config. */
internal class YtmSidecarCredential private constructor(
    val origin: String,
    private val token: String,
) {
    fun authenticate(connection: HttpURLConnection) {
        connection.setRequestProperty("Authorization", "Bearer $token")
    }

    fun encoded(): ByteArray = JSONObject()
        .put("pluginId", YtmSidecarManager.PLUGIN_ID)
        .put("origin", origin)
        .put("token", token)
        .toString().toByteArray(Charsets.UTF_8)

    companion object {
        private val originPattern = Regex("http://127\\.0\\.0\\.1:([1-9][0-9]{0,4})")
        private val tokenPattern = Regex("[0-9a-f]{64}")

        fun parse(bytes: ByteArray): YtmSidecarCredential? {
            if (bytes.isEmpty() || bytes.size > 16 * 1024) return null
            return runCatching {
                val record = JSONObject(bytes.toString(Charsets.UTF_8))
                if (record.opt("pluginId") != YtmSidecarManager.PLUGIN_ID) return null
                val origin = record.opt("origin") as? String ?: return null
                val port = originPattern.matchEntire(origin)?.groupValues?.get(1)?.toIntOrNull()
                if (port == null || port !in 1..65535) return null
                val token = record.opt("token") as? String ?: return null
                if (!tokenPattern.matches(token)) return null
                YtmSidecarCredential(origin, token)
            }.getOrNull()
        }
    }
}

/** App-scoped supervisor. All methods that may block run on the repository IO worker.
 * A fresh private publication directory is used every launch; an old port or bearer
 * can never be mistaken for the newly spawned child's readiness signal.
 */
internal class YtmSidecarManager(context: Context) {
    private val app = context.applicationContext
    private val sandbox = app.filesDir.canonicalFile
    private val serviceRoot = File(sandbox, "services/$PLUGIN_ID")
    private val credentialRoot = File(serviceRoot, "credentials")
    private val mirror = File(sandbox, "core/plugins/$PLUGIN_ID/sidecar.json")
    private val nativeRoot = File(app.applicationInfo.nativeLibraryDir)
    private val executable = File(nativeRoot, BINARY)

    private class Child(val process: Process, val directory: File) {
        var credential: YtmSidecarCredential? = null
    }

    // Repository serializes operations; volatile permits a cheap liveness probe.
    @Volatile private var child: Child? = null

    val available: Boolean = runCatching {
        executable.isFile && executable.canExecute() &&
            executable.canonicalFile.parentFile == nativeRoot.canonicalFile &&
            app.assets.open(ASSET).use { input ->
                val descriptor = JSONObject(readBounded(input, MAX_JSON).toString(Charsets.UTF_8))
                descriptor.optString("id") == PLUGIN_ID && descriptor.optString("runtime") == "http"
            }
    }.getOrDefault(false)

    fun isAlive(): Boolean = child?.process?.isAlive == true

    suspend fun start(current: () -> Boolean): YtmSidecarCredential {
        check(available) { "YouTube Music no está incluido en esta compilación." }
        if (!current()) throw CancellationException("Sidecar startup cancelled")
        child?.let { running ->
            val credential = running.credential
            if (running.process.isAlive && credential != null && probe(credential)) {
                if (!current()) throw CancellationException("Sidecar startup cancelled")
                return credential
            }
        }
        stop()
        privateDirectory(serviceRoot)
        privateDirectory(credentialRoot)
        val run = File(credentialRoot, "run-${UUID.randomUUID()}")
        privateDirectory(run)
        val tmp = File(serviceRoot, "tmp")
        privateDirectory(tmp)
        val process = try {
            ProcessBuilder(executable.absolutePath)
                .directory(serviceRoot)
                .redirectErrorStream(true)
                .apply {
                    environment().clear()
                    environment().putAll(mapOf(
                        "PATH" to "/system/bin",
                        "HOME" to serviceRoot.absolutePath,
                        "TMPDIR" to tmp.absolutePath,
                        "ANDROID_ROOT" to "/system",
                        "ANDROID_DATA" to "/data",
                        "YTM_BRIDGE_BIND" to "127.0.0.1:0",
                        "CIACCO_PLUGIN_DATA_DIR" to serviceRoot.absolutePath,
                        "YTM_BRIDGE_TOKEN_DIR" to run.absolutePath,
                        "YTM_BRIDGE_DISABLE_YT_DLP" to "1",
                    ))
                }
                .start()
        } catch (_: Exception) {
            deleteLaunchDirectory(run)
            throw IllegalStateException("No se pudo iniciar YouTube Music local.")
        }
        runCatching { process.outputStream.close() }
        // Drain the pipe without delaying readiness. Never forward arbitrary
        // child output (which could contain credentials or signed URLs).
        Thread({
            runCatching {
                process.inputStream.use { drainTimingLines(it) { line -> Log.i("YtmSidecar", line) } }
            }
        }, "CiaccoYtmTiming").apply { isDaemon = true; start() }
        val running = Child(process, run)
        child = running
        try {
            val deadline = SystemClock.elapsedRealtime() + STARTUP_MS
            val publication = File(run, "sidecar.json")
            while (current() && process.isAlive && SystemClock.elapsedRealtime() < deadline) {
                val credential = readCredential(publication, run)
                if (credential != null && probe(credential) && process.isAlive && current()) {
                    running.credential = credential
                    return credential
                }
                delay(POLL_MS)
            }
            if (!current()) throw CancellationException("Sidecar startup cancelled")
            throw IllegalStateException("YouTube Music local no respondió a tiempo.")
        } catch (cancelled: CancellationException) {
            stop()
            throw cancelled
        } catch (_: Exception) {
            stop()
            throw IllegalStateException("YouTube Music local no está disponible.")
        }
    }

    /** Publish only after verified management health on the exact child origin. */
    fun descriptorDirectory(credential: YtmSidecarCredential): File {
        val running = child ?: error("YouTube Music local no está disponible.")
        check(running.process.isAlive && running.credential === credential)
        val dir = File(running.directory, "descriptor")
        privateDirectory(dir)
        val descriptor = app.assets.open(ASSET).use { input ->
            JSONObject(readBounded(input, MAX_JSON).toString(Charsets.UTF_8))
        }
        check(descriptor.optString("id") == PLUGIN_ID && descriptor.optString("runtime") == "http")
        descriptor.remove("service")
        descriptor.put("endpoint", credential.origin)
        descriptor.put("allowLocalhost", true)
        descriptor.put("allowedDomains", org.json.JSONArray())
        descriptor.put("configSchema", org.json.JSONArray())
        descriptor.put("defaultEnabled", false)
        atomicPrivateWrite(File(dir, "manifest.json"), descriptor.toString().toByteArray(Charsets.UTF_8))
        return dir
    }

    /** Existing core auto-discovery: exact manifest origin + profile-local credential.
     * The bearer is not passed to setConfig, so it never appears in PluginInfoUi/SQLite.
     */
    fun publishCoreCredential(credential: YtmSidecarCredential) {
        val running = child ?: error("YouTube Music local no está disponible.")
        check(running.process.isAlive && running.credential === credential)
        val parent = mirror.parentFile ?: error("Perfil de plugin no disponible.")
        check(parent.isDirectory && parent.canonicalFile == parent.absoluteFile)
        privateDirectory(parent)
        atomicPrivateWrite(mirror, credential.encoded())
    }

    /** Only the exact app-owned ephemeral mirror is removed, never library/account data. */
    fun clearCoreCredential() {
        val parent = mirror.parentFile ?: return
        if (!parent.exists()) return
        check(parent.canonicalFile == parent.absoluteFile)
        // Files.deleteIfExists removes a link itself, not the referenced target.
        Files.deleteIfExists(mirror.toPath())
    }

    /** Wait for termination before returning; escalation is bounded. */
    fun stop() {
        val running = child ?: return
        val process = running.process
        if (process.isAlive) {
            runCatching { process.destroy() }
            runCatching { process.waitFor(STOP_GRACE_MS, TimeUnit.MILLISECONDS) }
            if (process.isAlive) {
                runCatching { process.destroyForcibly() }
                runCatching { process.waitFor(STOP_FORCE_MS, TimeUnit.MILLISECONDS) }
            }
        }
        if (process.isAlive) throw IllegalStateException("No se pudo detener YouTube Music local.")
        child = null
        deleteLaunchDirectory(running.directory)
    }

    private fun privateDirectory(dir: File) {
        // Validate every existing ancestor before creating any missing child;
        // the canonical sandbox handles Android's /data aliases without
        // allowing a symlink in a plugin directory to redirect our writes.
        val target = dir.absoluteFile.toPath().normalize()
        val root = sandbox.toPath()
        check(target.startsWith(root) && target != root)
        var parent = sandbox
        for (component in root.relativize(target)) {
            val next = File(parent, component.toString())
            if (!next.exists()) check(next.mkdir())
            check(next.isDirectory && next.canonicalFile == next.absoluteFile)
            parent = next
        }
        Os.chmod(parent.absolutePath, 448) // 0700
    }

    private fun atomicPrivateWrite(file: File, bytes: ByteArray) {
        val parent = file.parentFile ?: error("Directorio de plugin no disponible.")
        check(parent.isDirectory)
        val temporary = File.createTempFile(".ciacco-", ".tmp", parent)
        try {
            Os.chmod(temporary.absolutePath, 384) // 0600
            FileOutputStream(temporary).use { output ->
                output.write(bytes)
                output.fd.sync()
            }
            Files.move(temporary.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        } finally {
            temporary.delete()
        }
    }

    private fun readCredential(file: File, directory: File): YtmSidecarCredential? = runCatching {
        if (!file.isFile || file.canonicalFile != File(directory.canonicalFile, file.name) || file.length() > MAX_JSON) return null
        file.inputStream().use { YtmSidecarCredential.parse(readBounded(it, MAX_JSON)) }
    }.getOrNull()

    private fun probe(credential: YtmSidecarCredential): Boolean = runCatching {
        val connection = URL("${credential.origin}/v1/health").openConnection(Proxy.NO_PROXY) as HttpURLConnection
        try {
            connection.requestMethod = "GET"
            connection.connectTimeout = HEALTH_TIMEOUT_MS
            connection.readTimeout = HEALTH_TIMEOUT_MS
            connection.instanceFollowRedirects = false
            connection.useCaches = false
            credential.authenticate(connection)
            if (connection.responseCode != 200) return false
            val response = connection.inputStream.use { JSONObject(readBounded(it, MAX_JSON).toString(Charsets.UTF_8)) }
            // Public health omits this manager-only field, so status=ok alone
            // cannot authenticate readiness or validate a stale credential.
            response.optString("status") == "ok" &&
                response.optString("service") == "ciacco-ytm-bridge" &&
                response.opt("authenticated") is Boolean &&
                !response.optBoolean("ytDlp", false)
        } finally {
            connection.disconnect()
        }
    }.getOrDefault(false)

    private fun deleteLaunchDirectory(directory: File) {
        // Only generated UUID run directories. NIO walk does not follow links.
        runCatching {
            if (!directory.name.startsWith("run-") || directory.canonicalFile.parentFile != credentialRoot.canonicalFile) return
            UUID.fromString(directory.name.removePrefix("run-"))
            Files.walk(directory.toPath()).use { paths ->
                paths.sorted(Comparator.reverseOrder()).forEach { Files.deleteIfExists(it) }
            }
        }
    }

    companion object {
        const val PLUGIN_ID = "yt-music"
        private const val ASSET = "plugins/yt-music/manifest.json"
        private const val BINARY = "libciacco_ytm_bridge.so"
        private const val MAX_JSON = 16 * 1024
        private const val STARTUP_MS = 20_000L
        private const val POLL_MS = 120L
        private const val HEALTH_TIMEOUT_MS = 450
        private const val STOP_GRACE_MS = 3200L
        private const val STOP_FORCE_MS = 1000L
        private val TIMING_PATTERN = Regex(
            "CIACCO_TIMING stage=(search|artist|artist_tracks|artist_catalog|artist_enrich|album|album_catalog|album_enrich|playlist|playlist_catalog|playlist_enrich|resolve|first_chunk|visitor|warmup|related|radio) ms=[0-9]{1,9} outcome=(ok|error)",
        )

        /** Bounded line parser; oversized or non-allowlisted lines are discarded. */
        internal fun drainTimingLines(input: InputStream, emit: (String) -> Unit) {
            val line = ByteArrayOutputStream(128)
            var overflow = false
            val chunk = ByteArray(2048)
            while (true) {
                val count = input.read(chunk)
                if (count < 0) break
                for (index in 0 until count) {
                    val byte = chunk[index].toInt() and 0xff
                    if (byte == 10) {
                        if (!overflow) {
                            val text = line.toString(Charsets.UTF_8.name()).removeSuffix("\r")
                            if (TIMING_PATTERN.matches(text)) emit(text)
                        }
                        line.reset()
                        overflow = false
                    } else if (!overflow) {
                        if (line.size() >= 128) overflow = true else line.write(byte)
                    }
                }
            }
        }

        internal fun readBounded(input: InputStream, limit: Int): ByteArray {
            val bytes = ByteArrayOutputStream()
            val chunk = ByteArray(2048)
            while (true) {
                val count = input.read(chunk)
                if (count < 0) break
                if (bytes.size() + count > limit) error("Respuesta local demasiado grande.")
                bytes.write(chunk, 0, count)
            }
            return bytes.toByteArray()
        }
    }
}
