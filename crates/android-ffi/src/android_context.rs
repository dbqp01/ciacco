//! CPAL's Oboe backend consults Android's AudioTrack through ndk-context. A
//! Kotlin application has no NativeActivity to initialize that context for us.

use std::sync::OnceLock;

use jni::objects::{GlobalRef, JObject};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

// The Application and VM live for the process, not for an Activity or player.
// Keep the global reference valid across rotations, background playback and
// service restarts. A local JNI reference becomes invalid when install returns.
static APPLICATION: OnceLock<GlobalRef> = OnceLock::new();

pub(super) fn ready() -> bool {
    APPLICATION.get().is_some()
}

#[no_mangle]
pub extern "system" fn Java_io_ciacco_app_ffi_AndroidAudioContext_install(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    application: JObject<'_>,
) -> jboolean {
    if application.is_null() {
        return JNI_FALSE;
    }
    if ready() {
        return JNI_TRUE;
    }
    let Ok(vm) = env.get_java_vm() else {
        return JNI_FALSE;
    };
    let Ok(reference) = env.new_global_ref(application) else {
        return JNI_FALSE;
    };
    if reference.as_obj().is_null() {
        return JNI_FALSE;
    }
    APPLICATION.get_or_init(|| {
        // SAFETY: the VM and the global Application reference outlive all audio
        // workers. OnceLock serializes initialization before CoreHandle::boot.
        unsafe {
            ndk_context::initialize_android_context(
                vm.get_java_vm_pointer().cast(),
                reference.as_obj().as_raw().cast(),
            );
        }
        reference
    });
    JNI_TRUE
}
