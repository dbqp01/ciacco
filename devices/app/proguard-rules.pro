# AGP 9 enables strictFullModeForKeepRules; keep <init>() explicitly for reflective
# ML Kit providers, JNA, UniFFI and WorkManager workers.
-keep class com.google.mlkit.** { *; <init>(); }
-keep class com.google.android.gms.internal.mlkit_vision_barcode.** { *; <init>(); }
-keep class com.google.android.gms.internal.mlkit_vision_barcode_bundled.** { *; <init>(); }

# JNA reflects over its own classes and the structures UniFFI registers.
-dontwarn java.awt.**
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
-keep class io.ciacco.app.ffi.** { *; }

# Services and workers are instantiated by the framework.
-keep class io.ciacco.app.playback.PlaybackService { *; <init>(); }
-keep class io.ciacco.app.sync.SyncForegroundService { *; <init>(); }
-keep class io.ciacco.app.sync.SyncWorker { *; <init>(); }
