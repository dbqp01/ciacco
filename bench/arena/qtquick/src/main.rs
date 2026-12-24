#![windows_subsystem = "windows"]
#![allow(clippy::missing_safety_doc)]

use std::ffi::{c_char, c_int, CString};
use std::ptr;

use arena::scene::Scene;
use arena::Quad;

#[repr(C)]
pub struct FfiImage {
    width: u32,
    height: u32,
    data: *const u8,
    len: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct FfiQuad {
    image: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    opacity: f32,
}

pub struct SceneHandle {
    scene: Scene,
    quads: Vec<FfiQuad>,
}

#[no_mangle]
pub extern "C" fn arena_scene_new() -> *mut SceneHandle {
    Box::into_raw(Box::new(SceneHandle {
        scene: Scene::new(),
        quads: Vec::new(),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn arena_scene_free(handle: *mut SceneHandle) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

#[no_mangle]
pub unsafe extern "C" fn arena_scene_image_count(handle: *const SceneHandle) -> usize {
    (&*handle).scene.images.len()
}

#[no_mangle]
pub unsafe extern "C" fn arena_scene_image(
    handle: *const SceneHandle,
    index: usize,
    out: *mut FfiImage,
) -> bool {
    let scene = &*handle;
    let Some(image) = scene.scene.images.get(index) else {
        return false;
    };
    *out = FfiImage {
        width: image.width,
        height: image.height,
        data: image.rgba.as_ptr(),
        len: image.rgba.len(),
    };
    true
}

#[no_mangle]
pub unsafe extern "C" fn arena_scene_frame(
    handle: *mut SceneHandle,
    width: u32,
    height: u32,
    seconds: f32,
    out_quads: *mut *const FfiQuad,
    out_count: *mut usize,
) {
    let handle = &mut *handle;
    let quads: Vec<Quad> = handle.scene.frame(width, height, seconds);
    handle.quads.clear();
    for quad in quads {
        if quad.image > u32::MAX as usize
            || !quad.x.is_finite()
            || !quad.y.is_finite()
            || !quad.w.is_finite()
            || !quad.h.is_finite()
            || !quad.opacity.is_finite()
            || quad.w <= 0.0
            || quad.h <= 0.0
        {
            continue;
        }
        let opacity = quad.opacity.clamp(0.0, 1.0);
        if opacity <= 0.0 {
            continue;
        }
        handle.quads.push(FfiQuad {
            image: quad.image as u32,
            x: quad.x,
            y: quad.y,
            w: quad.w,
            h: quad.h,
            opacity,
        });
    }
    *out_quads = handle.quads.as_ptr();
    *out_count = handle.quads.len();
}

unsafe extern "C" {
    fn qtquick_run(argc: c_int, argv: *mut *mut c_char) -> c_int;
}

fn main() {
    let args: Vec<CString> = std::env::args()
        .map(|arg| CString::new(arg).expect("argumento con byte nulo"))
        .collect();
    let mut pointers: Vec<*mut c_char> = args.iter().map(|arg| arg.as_ptr().cast_mut()).collect();
    pointers.push(ptr::null_mut());
    let code = unsafe { qtquick_run(args.len() as c_int, pointers.as_mut_ptr()) };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_exposes_textures_and_animated_quads() {
        let handle = arena_scene_new();
        assert!(!handle.is_null());
        assert!(unsafe { arena_scene_image_count(handle) } > 4);
        let mut image = FfiImage {
            width: 0,
            height: 0,
            data: ptr::null(),
            len: 0,
        };
        assert!(unsafe { arena_scene_image(handle, 0, &mut image) });
        assert_eq!(image.len, image.width as usize * image.height as usize * 4);
        assert!(!image.data.is_null());

        let mut quads = ptr::null();
        let mut count = 0;
        unsafe { arena_scene_frame(handle, 1120, 700, 0.0, &mut quads, &mut count) };
        let idle = unsafe { std::slice::from_raw_parts(quads, count) }.to_vec();
        unsafe { arena_scene_frame(handle, 1120, 700, 5.0, &mut quads, &mut count) };
        let active = unsafe { std::slice::from_raw_parts(quads, count) }.to_vec();
        assert!(!idle.is_empty());
        assert!(idle
            .iter()
            .all(|q| q.image < unsafe { arena_scene_image_count(handle) } as u32));
        assert!(idle.iter().zip(&active).any(|(a, b)| {
            a.image != b.image || (a.x - b.x).abs() > 0.001 || (a.opacity - b.opacity).abs() > 0.001
        }));
        unsafe { arena_scene_free(handle) };
    }
}
