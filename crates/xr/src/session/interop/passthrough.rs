//! Meta's passthrough handed in with a frame (`XR_FB_passthrough`). The `openxr` crate makes the
//! cameras' feed and its layer with safe calls, and has a builder for the frame's layer struct
//! (`XrCompositionLayerPassthroughFB`), but does not export that builder (0.22). The struct is
//! filled here and lent out as the layer the frame stream takes, with its `SAFETY` note.

use std::marker::PhantomData;
use std::ptr;

use openxr as xr;
use xr::sys;
use xr::sys::Handle as _;

/// A frame's layer showing Meta's passthrough layer `'a` lends.
pub(in crate::session) struct PassthroughLayer<'a> {
    raw: sys::CompositionLayerPassthroughFB,
    _layer: PhantomData<&'a xr::PassthroughLayerFB>,
}

impl<'a> PassthroughLayer<'a> {
    /// `layer` as a frame's layer with `flags`. It has no space of its own: the runtime puts the
    /// cameras' picture where the room is.
    pub(in crate::session) fn new(layer: &'a xr::PassthroughLayerFB, flags: xr::CompositionLayerFlags) -> PassthroughLayer<'a> {
        let raw = sys::CompositionLayerPassthroughFB {
            ty: sys::CompositionLayerPassthroughFB::TYPE,
            next: ptr::null(),
            flags,
            space: sys::Space::NULL,
            layer_handle: layer.as_raw(),
        };
        PassthroughLayer { raw, _layer: PhantomData }
    }

    /// The layer as the frame stream takes its layers.
    pub(in crate::session) fn as_base(&self) -> &xr::CompositionLayerBase<'a, xr::Vulkan> {
        // SAFETY: `CompositionLayerBase` is `repr(transparent)` over `XrCompositionLayerBaseHeader`
        // (type, next, flags, space), the fields the `repr(C)` `XrCompositionLayerPassthroughFB`
        // begins with: OpenXR reads every layer through that header and its type, as the crate's
        // own builder lends its layers. The reference lives no longer than `self`, and the
        // passthrough layer it names is borrowed for `'a`.
        unsafe { &*ptr::from_ref(&self.raw).cast::<xr::CompositionLayerBase<'a, xr::Vulkan>>() }
    }
}

#[cfg(test)]
mod tests {
    use std::mem::{align_of, offset_of, size_of};

    use super::*;

    /// What [`PassthroughLayer::as_base`] stands on: the passthrough layer struct begins with the
    /// layer header's fields, in its places, and the crate's base layer is that header alone.
    #[test]
    fn the_passthrough_layer_begins_with_the_layer_header() {
        type Layer = sys::CompositionLayerPassthroughFB;
        type Header = sys::CompositionLayerBaseHeader;
        assert_eq!(offset_of!(Layer, ty), offset_of!(Header, ty));
        assert_eq!(offset_of!(Layer, next), offset_of!(Header, next));
        assert_eq!(offset_of!(Layer, flags), offset_of!(Header, layer_flags));
        assert_eq!(offset_of!(Layer, space), offset_of!(Header, space));
        assert!(size_of::<Layer>() >= size_of::<Header>() && align_of::<Layer>() >= align_of::<Header>());
        assert_eq!(size_of::<xr::CompositionLayerBase<'static, xr::Vulkan>>(), size_of::<Header>());
        assert_eq!(align_of::<xr::CompositionLayerBase<'static, xr::Vulkan>>(), align_of::<Header>());
    }
}
