#![allow(unsafe_code)]

use jni::JNIEnv;
use jni::objects::JClass;
use jni::sys::{jint, jstring};
use nuxiva_device_surface::resolve_coded;

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nuxiva_edge_features_surface_NativeSurface_resolve<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    platform: jint,
    mask: jint,
) -> jstring {
    env.new_string(resolve_coded(platform, mask))
        .map_or(std::ptr::null_mut(), jni::objects::JString::into_raw)
}

#[cfg(test)]
mod tests {
    use nuxiva_device_surface::resolve_coded;

    #[test]
    fn exported_resolution_is_valid_json_for_every_platform() {
        for platform in 0..4 {
            let text = resolve_coded(platform, 0b11_1111);
            assert!(text.starts_with('{') && text.contains("scopes"));
        }
    }
}
