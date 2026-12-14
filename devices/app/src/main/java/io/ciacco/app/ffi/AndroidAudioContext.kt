package io.ciacco.app.ffi

import android.content.Context

/** UniFFI registers with JNA; it does not give CPAL an Android VM or Application reference. */
internal object AndroidAudioContext {
    init {
        System.loadLibrary("ciacco_android_ffi")
    }

    fun prepare(context: Context) {
        check(install(context.applicationContext)) {
            "No se pudo preparar el contexto de audio de Android."
        }
    }

    private external fun install(application: Context): Boolean
}
