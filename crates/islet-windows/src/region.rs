//! Window regions: limit where a window is drawn and hit-tested.
//!
//! Windows only delivers mouse input to the part of a window inside its
//! region, so clicks anywhere else fall through to the windows below. This
//! costs nothing while idle: there is no polling and no input hook.

use std::ffi::c_void;

use islet_core::hit_area::HitArea;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, HGDIOBJ, HRGN, RGN_ERROR, RGN_OR,
    SetWindowRgn,
};

/// Errors from changing a window region.
#[derive(Debug, thiserror::Error)]
pub enum RegionError {
    #[error("failed to create the window region")]
    Create,
    #[error("failed to apply the window region")]
    Apply,
}

/// A top-level window owned by this process.
#[derive(Debug, Clone, Copy)]
pub struct OwnWindow(pub(crate) HWND);

impl OwnWindow {
    /// Wraps a raw window handle.
    ///
    /// # Safety
    ///
    /// `hwnd` must be a valid top-level window handle created by this process
    /// and must stay valid while the returned value is used.
    #[must_use]
    pub unsafe fn from_raw(hwnd: *mut c_void) -> Self {
        Self(HWND(hwnd))
    }

    /// Makes only `areas` of the window visible and clickable, or none of it
    /// when `areas` is empty. Overlapping areas simply merge. Coordinates are
    /// relative to the window's top-left corner, which equals the client area
    /// for borderless windows.
    ///
    /// # Errors
    ///
    /// Returns an error if the region cannot be created or applied.
    pub fn set_region(self, areas: &[HitArea]) -> Result<(), RegionError> {
        let region = union(areas)?;
        // SAFETY: `self.0` is a valid window of this process (see `from_raw`),
        // and `region` is a freshly created region handle.
        let applied = unsafe { SetWindowRgn(self.0, Some(region), true) };
        if applied == 0 {
            // The system only takes ownership of the region on success.
            delete(region);
            return Err(RegionError::Apply);
        }
        Ok(())
    }
}

/// Builds one region covering all `areas`. The caller owns the result.
fn union(areas: &[HitArea]) -> Result<HRGN, RegionError> {
    // SAFETY: this GDI call only allocates a region from plain integers.
    let total = checked(unsafe { CreateRectRgn(0, 0, 0, 0) })?;
    for area in areas {
        let part = match create_region(area) {
            Ok(part) => part,
            Err(err) => {
                delete(total);
                return Err(err);
            }
        };
        // SAFETY: both regions are valid and owned here; `total` is both a
        // source and the destination, which `CombineRgn` allows.
        let combined = unsafe { CombineRgn(Some(total), Some(total), Some(part), RGN_OR) };
        delete(part);
        if combined == RGN_ERROR {
            delete(total);
            return Err(RegionError::Create);
        }
    }
    Ok(total)
}

fn create_region(area: &HitArea) -> Result<HRGN, RegionError> {
    let left = area.rect.origin.x;
    let top = area.rect.origin.y;
    let right = left.saturating_add(to_i32(area.rect.size.width));
    let bottom = top.saturating_add(to_i32(area.rect.size.height));
    // SAFETY: these GDI calls only allocate a region from plain integers.
    let region = unsafe {
        if area.corner_radius == 0 {
            CreateRectRgn(left, top, right, bottom)
        } else {
            let diameter = to_i32(area.corner_radius).saturating_mul(2);
            // Round-rect regions come out one pixel short on the right and
            // bottom edges, so extend them by one.
            CreateRoundRectRgn(
                left,
                top,
                right.saturating_add(1),
                bottom.saturating_add(1),
                diameter,
                diameter,
            )
        }
    };
    checked(region)
}

fn checked(region: HRGN) -> Result<HRGN, RegionError> {
    if region.is_invalid() {
        Err(RegionError::Create)
    } else {
        Ok(region)
    }
}

/// Frees a region nothing else owns.
fn delete(region: HRGN) {
    // SAFETY: callers only pass regions they created and still own.
    unsafe {
        let _ = DeleteObject(HGDIOBJ(region.0));
    }
}

fn to_i32(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
