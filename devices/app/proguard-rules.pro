# AGP 9 enables strictFullModeForKeepRules; keep <init>() explicitly for reflective ML Kit providers.
-keep class com.google.mlkit.** { *; <init>(); }
-keep class com.google.android.gms.internal.mlkit_vision_barcode.** { *; <init>(); }
-keep class com.google.android.gms.internal.mlkit_vision_barcode_bundled.** { *; <init>(); }
