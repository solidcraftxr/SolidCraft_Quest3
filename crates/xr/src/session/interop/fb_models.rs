//! The controllers' models on Meta's headsets (`XR_FB_render_model`), where the runtime does not
//! have `XR_EXT_render_model`: the runtime lists the models it has, and hands out each one's glTF
//! asset by its key. A model's origin is its controller's grip pose, and the runtime does not move
//! its parts. Listing and loading are here with their `SAFETY` notes (the `openxr` crate's own
//! list leaves the entries' types unset, and its load has no cap); the properties come from its
//! safe call.

use std::ptr;

use openxr as xr;
use xr::sys;

use super::super::Error;

/// The two controllers' model paths, left first.
pub(in crate::session) const PATHS: [&str; 2] = ["/model_fb/controller/left", "/model_fb/controller/right"];

/// The longest list of model paths taken (a headset has a few: the controllers, keyboards).
const MAX_LISTED: u32 = 64;

/// The largest asset taken (bytes): a controller's model with its pictures is a few megabytes.
const MAX_ASSET: u32 = 64 << 20;

/// One controller's model as the runtime hands it out.
pub(in crate::session) struct FbModel {
    /// The model's key and version: models with the same are the same asset.
    pub cache: [u8; 16],
    /// The hand whose controller it is (left first).
    pub hand: usize,
    /// The glTF asset (GLB).
    pub glb: Vec<u8>,
}

/// `result` as an error saying `what` failed.
fn check(what: &'static str, result: sys::Result) -> Result<(), Error> {
    if result.into_raw() < 0 { Err(Error::xr(what, result)) } else { Ok(()) }
}

/// The id a model of `key` at `version` goes by: its key, its version, and a mark of its own so
/// that it never equals an `XR_EXT_render_model` asset's id.
fn cache_id(key: sys::RenderModelKeyFB, version: u32) -> [u8; 16] {
    let mut id = [0; 16];
    id[..8].copy_from_slice(&key.into_raw().to_le_bytes());
    id[8..12].copy_from_slice(&version.to_le_bytes());
    id[12..].copy_from_slice(b"FBrm");
    id
}

/// The model paths the runtime has; it must have listed them before it tells a model's
/// properties.
fn listed(fns: &xr::raw::RenderModelFB, session: &xr::Session<xr::Vulkan>) -> Result<Vec<xr::Path>, Error> {
    let mut count = 0;
    // SAFETY: a count-only call (no capacity, no array) on the open session the functions were
    // loaded for.
    check("listing the controller models", unsafe { (fns.enumerate_render_model_paths)(session.as_raw(), 0, &mut count, ptr::null_mut()) })?;
    if count > MAX_LISTED {
        return Err(Error::xr("listing the controller models", sys::Result::ERROR_SIZE_INSUFFICIENT));
    }
    let blank = sys::RenderModelPathInfoFB { ty: sys::RenderModelPathInfoFB::TYPE, next: ptr::null_mut(), path: xr::Path::NULL };
    let mut paths = vec![blank; count as usize];
    // SAFETY: `paths` holds `count` entries, each with its type set, and the runtime writes at
    // most that many.
    check("listing the controller models", unsafe { (fns.enumerate_render_model_paths)(session.as_raw(), count, &mut count, paths.as_mut_ptr()) })?;
    paths.truncate(count as usize);
    Ok(paths.into_iter().map(|p| p.path).collect())
}

/// The asset of the model `key`, at most [`MAX_ASSET`] bytes.
fn load(fns: &xr::raw::RenderModelFB, session: &xr::Session<xr::Vulkan>, key: sys::RenderModelKeyFB) -> Result<Vec<u8>, Error> {
    let info = sys::RenderModelLoadInfoFB { ty: sys::RenderModelLoadInfoFB::TYPE, next: ptr::null_mut(), model_key: key };
    let mut buffer = sys::RenderModelBufferFB {
        ty: sys::RenderModelBufferFB::TYPE,
        next: ptr::null_mut(),
        buffer_capacity_input: 0,
        buffer_count_output: 0,
        buffer: ptr::null_mut(),
    };
    // SAFETY: a size-only call (no capacity, no buffer) for a key the runtime gave this session.
    check("reading a controller model", unsafe { (fns.load_render_model)(session.as_raw(), &info, &mut buffer) })?;
    let size = buffer.buffer_count_output;
    if size == 0 || size > MAX_ASSET {
        return Err(Error::xr("reading a controller model", sys::Result::ERROR_SIZE_INSUFFICIENT));
    }
    let mut glb = vec![0u8; size as usize];
    buffer.buffer_capacity_input = size;
    buffer.buffer = glb.as_mut_ptr();
    // SAFETY: `glb` has room for the `size` bytes the runtime asked for, and lives past the call.
    check("reading a controller model", unsafe { (fns.load_render_model)(session.as_raw(), &info, &mut buffer) })?;
    glb.truncate((buffer.buffer_count_output as usize).min(size as usize));
    Ok(glb)
}

/// The two controllers' models the runtime has now, left first. A controller the runtime has no
/// model for yet (it is off, or not found) is left out: asked again, it may have one.
pub(in crate::session) fn controller_models(instance: &xr::Instance, session: &xr::Session<xr::Vulkan>) -> Result<Vec<FbModel>, Error> {
    let Some(fns) = instance.exts().fb_render_model else { return Ok(Vec::new()) };
    let listed = listed(&fns, session)?;
    let mut models = Vec::new();
    for (hand, name) in PATHS.into_iter().enumerate() {
        let path = instance.string_to_path(name).map_err(|e| Error::xr("naming a controller model", e))?;
        if !listed.contains(&path) {
            continue;
        }
        // Either glTF subset: one mesh and picture, or several with see-through pictures.
        let subsets = sys::RenderModelFlagsFB::SUPPORTS_GLTF_2_0_SUBSET_1 | sys::RenderModelFlagsFB::SUPPORTS_GLTF_2_0_SUBSET_2;
        let properties = session.get_render_model_properties_fb(path, subsets).map_err(|e| Error::xr("reading a controller model", e))?;
        if properties.model_key == sys::RenderModelKeyFB::NULL {
            continue;
        }
        let glb = load(&fns, session, properties.model_key)?;
        log::info!("VR: the {name} model is {:?}, {} bytes", properties.model_name, glb.len());
        models.push(FbModel { cache: cache_id(properties.model_key, properties.model_version), hand, glb });
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two versions of a model, or two models, are two assets; neither is ever taken for an
    /// `XR_EXT_render_model` asset (a UUID, whose last bytes are not these).
    #[test]
    fn a_models_id_is_its_key_and_version() {
        let a = cache_id(sys::RenderModelKeyFB::from_raw(7), 1);
        assert_ne!(a, cache_id(sys::RenderModelKeyFB::from_raw(7), 2));
        assert_ne!(a, cache_id(sys::RenderModelKeyFB::from_raw(8), 1));
        assert_eq!(a, cache_id(sys::RenderModelKeyFB::from_raw(7), 1));
        assert_eq!(&a[12..], b"FBrm");
    }
}
