#!/usr/bin/env node
/**
 * Patches the Tauri-generated Android project (`src-tauri/gen/android`) after
 * `npx tauri android init --ci`:
 *  1. Adds required audio & foreground-service permissions and registers
 *     `PlaybackForegroundService` in `AndroidManifest.xml`.
 *  2. Generates `PlaybackForegroundService.kt` (minimal foreground media playback service).
 *  3. Updates `MainActivity.kt` to request `READ_MEDIA_AUDIO` (API 33+) /
 *     `READ_EXTERNAL_STORAGE` (API <= 32) at launch and start the foreground service.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');
const androidMainDir = path.join(repoRoot, 'src-tauri', 'gen', 'android', 'app', 'src', 'main');
const manifestPath = path.join(androidMainDir, 'AndroidManifest.xml');
const javaRootDir = path.join(androidMainDir, 'java');

function findMainActivity(dir) {
    if (!fs.existsSync(dir)) return null;
    const entries = fs.readdirSync(dir, { withFileTypes: true });
    for (const entry of entries) {
        const fullPath = path.join(dir, entry.name);
        if (entry.isDirectory()) {
            const found = findMainActivity(fullPath);
            if (found) return found;
        } else if (entry.isFile() && entry.name === 'MainActivity.kt') {
            return fullPath;
        }
    }
    return null;
}

function patchManifest() {
    if (!fs.existsSync(manifestPath)) {
        throw new Error(`AndroidManifest.xml not found at ${manifestPath}`);
    }

    let manifest = fs.readFileSync(manifestPath, 'utf8');

    const permissions = [
        {
            name: 'android.permission.INTERNET',
            tag: '    <uses-permission android:name="android.permission.INTERNET" />',
        },
        {
            name: 'android.permission.READ_MEDIA_AUDIO',
            tag: '    <uses-permission android:name="android.permission.READ_MEDIA_AUDIO" />',
        },
        {
            name: 'android.permission.READ_EXTERNAL_STORAGE',
            tag: '    <uses-permission android:name="android.permission.READ_EXTERNAL_STORAGE" android:maxSdkVersion="32" />',
        },
        {
            name: 'android.permission.WAKE_LOCK',
            tag: '    <uses-permission android:name="android.permission.WAKE_LOCK" />',
        },
        {
            name: 'android.permission.FOREGROUND_SERVICE',
            tag: '    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />',
        },
        {
            name: 'android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK',
            tag: '    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK" />',
        },
        {
            name: 'android.permission.POST_NOTIFICATIONS',
            tag: '    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />',
        },
    ];

    const missingPermissions = permissions
        .filter((perm) => !manifest.includes(`android:name="${perm.name}"`))
        .map((perm) => perm.tag);

    if (missingPermissions.length > 0) {
        const applicationIdx = manifest.indexOf('<application');
        if (applicationIdx === -1) {
            throw new Error('Could not locate <application> tag in AndroidManifest.xml');
        }
        manifest =
            manifest.slice(0, applicationIdx) +
            missingPermissions.join('\n') +
            '\n\n    ' +
            manifest.slice(applicationIdx);
    }

    if (!manifest.includes('android:name=".PlaybackForegroundService"')) {
        const serviceBlock = [
            '        <service',
            '            android:name=".PlaybackForegroundService"',
            '            android:foregroundServiceType="mediaPlayback"',
            '            android:exported="false" />',
        ].join('\n');

        const closingAppIdx = manifest.lastIndexOf('</application>');
        if (closingAppIdx === -1) {
            throw new Error('Could not locate </application> tag in AndroidManifest.xml');
        }
        manifest =
            manifest.slice(0, closingAppIdx) +
            serviceBlock +
            '\n    ' +
            manifest.slice(closingAppIdx);
    }

    fs.writeFileSync(manifestPath, manifest, 'utf8');
    console.log(`[patch-android] Patched ${path.relative(repoRoot, manifestPath)}`);
}

function patchKotlinSources() {
    const mainActivityPath = findMainActivity(javaRootDir);
    if (!mainActivityPath) {
        throw new Error(`MainActivity.kt not found under ${javaRootDir}`);
    }

    const existingMain = fs.readFileSync(mainActivityPath, 'utf8');
    const pkgMatch = existingMain.match(/^\s*package\s+([A-Za-z0-9_.]+)/m);
    const packageName = pkgMatch ? pkgMatch[1] : 'com.digimezzo.dopamine';
    const packageDir = path.dirname(mainActivityPath);

    const servicePath = path.join(packageDir, 'PlaybackForegroundService.kt');
    const serviceSource = `package ${packageName}

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder

class PlaybackForegroundService : Service() {
    companion object {
        const val CHANNEL_ID = "dopamine_playback_channel"
        const val NOTIFICATION_ID = 1001
        const val ACTION_STOP = "${packageName}.ACTION_STOP_PLAYBACK_SERVICE"
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        createNotificationChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return START_NOT_STICKY
        }

        val launchIntent = Intent(this, MainActivity::class.java).apply {
            this.flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pendingIntent = PendingIntent.getActivity(
            this,
            0,
            launchIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, CHANNEL_ID)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }

        val notification = builder
            .setContentTitle("Dopamine")
            .setContentText("Audio playback active")
            .setSmallIcon(applicationInfo.icon)
            .setOngoing(true)
            .setContentIntent(pendingIntent)
            .build()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }

        return START_STICKY
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Dopamine Playback",
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = "Keeps Dopamine audio playback active in the background"
                setShowBadge(false)
            }
            val manager = getSystemService(NotificationManager::class.java)
            manager?.createNotificationChannel(channel)
        }
    }
}
`;

    const mainActivitySource = `package ${packageName}

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle

class MainActivity : TauriActivity() {
    companion object {
        private const val AUDIO_PERMISSION_REQUEST_CODE = 1001

        init {
            try {
                System.loadLibrary("c++_shared")
            } catch (_: Throwable) {
                // Ignore if already loaded or unavailable in test environments.
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestAudioPermissions()
    }

    override fun onDestroy() {
        if (isFinishing) {
            stopPlaybackService()
        }
        super.onDestroy()
    }

    private fun requestAudioPermissions() {
        val needed = mutableListOf<String>()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (checkSelfPermission(Manifest.permission.READ_MEDIA_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                needed.add(Manifest.permission.READ_MEDIA_AUDIO)
            }
            if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                needed.add(Manifest.permission.POST_NOTIFICATIONS)
            }
        } else {
            if (checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
                needed.add(Manifest.permission.READ_EXTERNAL_STORAGE)
            }
        }

        if (needed.isNotEmpty()) {
            requestPermissions(needed.toTypedArray(), AUDIO_PERMISSION_REQUEST_CODE)
        }
    }

    @Suppress("unused")
    private fun startPlaybackService() {
        try {
            val intent = Intent(this, PlaybackForegroundService::class.java)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                startForegroundService(intent)
            } else {
                startService(intent)
            }
        } catch (_: Throwable) {
            // Gracefully ignore if OS restricts foreground service startup.
        }
    }

    private fun stopPlaybackService() {
        try {
            val intent = Intent(this, PlaybackForegroundService::class.java).apply {
                action = PlaybackForegroundService.ACTION_STOP
            }
            startService(intent)
        } catch (_: Throwable) {
            // Ignore shutdown errors.
        }
    }
}
`;

    fs.writeFileSync(servicePath, serviceSource, 'utf8');
    fs.writeFileSync(mainActivityPath, mainActivitySource, 'utf8');
    console.log(`[patch-android] Wrote ${path.relative(repoRoot, servicePath)}`);
    console.log(`[patch-android] Updated ${path.relative(repoRoot, mainActivityPath)}`);
}

patchManifest();
patchKotlinSources();
