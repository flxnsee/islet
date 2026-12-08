//! Live window thumbnails, drawn by the desktop window manager.
//!
//! `DwmRegisterThumbnail` asks the window manager to draw another window,
//! scaled, into one of our own windows. Nothing is read from or loaded
//! into the other process: the window manager composes the image it
//! already has, and keeps it live for as long as the thumbnail is
//! registered. A minimized window shows how it last looked.

use islet_core::apps::WindowId;
use islet_core::layout::{Point, Rect, Size};
use islet_core::preview;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_EXTENDED_FRAME_BOUNDS,
    DwmGetWindowAttribute, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail,
    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsWindow};
use windows_core::BOOL;

use crate::apps::to_hwnd;
use crate::region::OwnWindow;

/// Errors from showing a window's thumbnail.
#[derive(Debug, thiserror::Error)]
pub enum ThumbnailError {
    #[error("the window no longer exists")]
    Gone,
    #[error("failed to register the thumbnail")]
    Register(#[source] windows_core::Error),
    #[error("failed to place the thumbnail")]
    Place(#[source] windows_core::Error),
}

/// A live thumbnail of another window, drawn into one of ours. Dropping it
/// removes the thumbnail.
#[derive(Debug)]
pub struct Thumbnail {
    id: isize,
    source: HWND,
}

// SAFETY: the thumbnail id and the source handle are plain values. The
// thumbnail functions take them from any thread of the process that
// registered the thumbnail; nothing here is tied to one thread.
unsafe impl Send for Thumbnail {}

impl OwnWindow {
    /// Starts drawing a live thumbnail of `source` into this window. It
    /// stays hidden until [`Thumbnail::place`] puts it somewhere.
    ///
    /// # Errors
    ///
    /// Returns an error if the window is gone, or the window manager
    /// refuses the thumbnail (for example for a window of an elevated app).
    pub fn thumbnail(self, source: WindowId) -> Result<Thumbnail, ThumbnailError> {
        let source = to_hwnd(source);
        // SAFETY: `IsWindow` accepts any value and only reports whether it
        // names a window.
        if !unsafe { IsWindow(Some(source)) }.as_bool() {
            return Err(ThumbnailError::Gone);
        }
        // SAFETY: `self.0` is a valid top-level window of this process (see
        // `OwnWindow::from_raw`), and `source` was just checked.
        let id =
            unsafe { DwmRegisterThumbnail(self.0, source) }.map_err(ThumbnailError::Register)?;
        Ok(Thumbnail { id, source })
    }
}

impl Thumbnail {
    /// Shows the thumbnail in `frame`, in physical pixels of the
    /// destination window's client area, at `opacity` (255 is opaque).
    ///
    /// The window keeps its shape and is centred in the frame, never larger
    /// than it really is. Only the window's visible frame is drawn, without
    /// the invisible resize borders around it.
    ///
    /// # Errors
    ///
    /// Returns an error if the window manager refuses the new placement.
    pub fn place(&self, frame: Rect, opacity: u8) -> Result<(), ThumbnailError> {
        let source = self.visible_source();
        let size = match source {
            Some(rect) => Size {
                width: u32::try_from(rect.right - rect.left).unwrap_or(0),
                height: u32::try_from(rect.bottom - rect.top).unwrap_or(0),
            },
            None => self.source_size(),
        };
        let mut properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
            fSourceClientAreaOnly: BOOL::from(false),
            ..Default::default()
        };
        if let Some(destination) = preview::fit(size, frame) {
            properties.dwFlags |= DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY;
            properties.rcDestination = to_rect(destination);
            properties.opacity = opacity;
            properties.fVisible = BOOL::from(opacity > 0);
            if let Some(source) = source {
                properties.dwFlags |= DWM_TNP_RECTSOURCE;
                properties.rcSource = source;
            }
        }
        self.update(&properties)
    }

    /// Hides the thumbnail without removing it.
    ///
    /// # Errors
    ///
    /// Returns an error if the window manager refuses the change.
    pub fn hide(&self) -> Result<(), ThumbnailError> {
        self.update(&DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE,
            fVisible: BOOL::from(false),
            ..Default::default()
        })
    }

    fn update(&self, properties: &DWM_THUMBNAIL_PROPERTIES) -> Result<(), ThumbnailError> {
        // SAFETY: `self.id` is a registered thumbnail, and `properties`
        // lives for the duration of the call.
        unsafe { DwmUpdateThumbnailProperties(self.id, properties) }.map_err(ThumbnailError::Place)
    }

    /// The size the window manager has for the window.
    fn source_size(&self) -> Size {
        // SAFETY: `self.id` is a registered thumbnail.
        match unsafe { DwmQueryThumbnailSourceSize(self.id) } {
            Ok(size) => Size {
                width: u32::try_from(size.cx).unwrap_or(0),
                height: u32::try_from(size.cy).unwrap_or(0),
            },
            Err(_) => Size {
                width: 0,
                height: 0,
            },
        }
    }

    /// The window's visible frame relative to its own top-left corner,
    /// leaving out the invisible resize borders, or `None` when it cannot
    /// be told (a minimized window, or one the window manager does not
    /// frame).
    fn visible_source(&self) -> Option<RECT> {
        // SAFETY: a stale handle makes these calls fail; nothing is written
        // past the structures passed in.
        unsafe {
            if IsIconic(self.source).as_bool() {
                return None;
            }
            let mut window = RECT::default();
            GetWindowRect(self.source, &raw mut window).ok()?;
            let mut frame = RECT::default();
            DwmGetWindowAttribute(
                self.source,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut frame).cast(),
                u32::try_from(size_of::<RECT>()).ok()?,
            )
            .ok()?;
            let inside = frame.left >= window.left
                && frame.top >= window.top
                && frame.right <= window.right
                && frame.bottom <= window.bottom
                && frame.right > frame.left
                && frame.bottom > frame.top;
            inside.then(|| RECT {
                left: frame.left - window.left,
                top: frame.top - window.top,
                right: frame.right - window.left,
                bottom: frame.bottom - window.top,
            })
        }
    }
}

impl Drop for Thumbnail {
    fn drop(&mut self) {
        // SAFETY: `self.id` is a registered thumbnail, unregistered once.
        if let Err(err) = unsafe { DwmUnregisterThumbnail(self.id) } {
            tracing::debug!(error = %err, "failed to unregister a thumbnail");
        }
    }
}

fn to_rect(rect: Rect) -> RECT {
    let Point { x, y } = rect.origin;
    RECT {
        left: x,
        top: y,
        right: x.saturating_add(i32::try_from(rect.size.width).unwrap_or(i32::MAX)),
        bottom: y.saturating_add(i32::try_from(rect.size.height).unwrap_or(i32::MAX)),
    }
}
