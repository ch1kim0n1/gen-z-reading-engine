//! OCR for scanned document pages.
//!
//! macOS backend: Apple Vision (Neural Engine, no network, no bundled binary).
//! Other platforms: honest `Unsupported` error — never silent fake success.
//! Input pixels are treated as untrusted data derived from hostile documents.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum OcrError {
    #[error("OCR is not supported on this platform yet")]
    Unsupported,
    #[error("OCR backend unavailable: {0}")]
    Unavailable(String),
    #[error("OCR failed: {0}")]
    Failed(String),
    #[error("empty image")]
    EmptyImage,
}

pub type OcrResult<T> = Result<T, OcrError>;

/// One recognized line of text in reading order as reported by the backend.
#[derive(Debug, Clone)]
pub struct OcrLine {
    pub text: String,
    /// Backend confidence in [0, 1] when reported.
    pub confidence: Option<f32>,
}

/// Recognize text lines in an RGB image. Pixel dimensions are bounded by the
/// caller; extremely large images are downscaled inside the backend wrapper.
#[cfg(target_os = "macos")]
pub fn recognize_text(img: &image::RgbImage) -> OcrResult<Vec<OcrLine>> {
    macos::recognize(img)
}

#[cfg(not(target_os = "macos"))]
pub fn recognize_text(_img: &image::RgbImage) -> OcrResult<Vec<OcrLine>> {
    Err(OcrError::Unsupported)
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use image::{RgbImage, imageops};
    use objc2::AllocAnyThread;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_core_foundation::CFRetained;
    use objc2_core_graphics::{
        CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage,
    };
    use objc2_foundation::{NSArray, NSDictionary, NSString};
    use objc2_vision::{
        VNImageRequestHandler, VNRecognizeTextRequest, VNRecognizeTextRequestRevision3, VNRequest,
        VNRequestTextRecognitionLevel,
    };

    use super::{OcrError, OcrLine, OcrResult};

    /// Accurate recognition degrades or fails on oversized rasters; normalized
    /// geometry is invariant under this bound. 1800px keeps a 150-dpi A4 page
    /// (~1753px) native while making 300-dpi pages safe.
    const MAX_VISION_DIMENSION: u32 = 1_800;

    pub fn recognize(img: &RgbImage) -> OcrResult<Vec<OcrLine>> {
        if img.width() == 0 || img.height() == 0 {
            return Err(OcrError::EmptyImage);
        }
        let prepared = prepare(img);
        let cg = cg_image_from_rgb(&prepared)?;

        unsafe {
            let options: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::new();
            let handler = VNImageRequestHandler::initWithCGImage_options(
                VNImageRequestHandler::alloc(),
                &cg,
                &options,
            );

            let request = VNRecognizeTextRequest::init(VNRecognizeTextRequest::alloc());
            request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
            request.setUsesLanguageCorrection(true);
            // Pin revision 3 so an OS update cannot silently change recognition
            // behavior under a shipped build.
            request.setRevision(VNRecognizeTextRequestRevision3);
            // Per-image language detection: Vision's default is English-only,
            // under which non-English pages can return zero observations.
            request.setAutomaticallyDetectsLanguage(true);

            let requests = NSArray::from_retained_slice(&[Retained::cast_unchecked::<VNRequest>(
                request.clone(),
            )]);
            handler.performRequests_error(&requests).map_err(|error| {
                OcrError::Unavailable(format!("Vision performRequests: {error}"))
            })?;

            let Some(results) = request.results() else {
                return Ok(Vec::new());
            };
            let mut lines = Vec::with_capacity(results.len());
            for observation in results.iter() {
                let candidates = observation.topCandidates(1);
                if let Some(text) = candidates.iter().next() {
                    lines.push(OcrLine {
                        text: text.string().to_string(),
                        confidence: Some(text.confidence()),
                    });
                }
            }
            Ok(lines)
        }
    }

    fn prepare(img: &RgbImage) -> std::borrow::Cow<'_, RgbImage> {
        let longest = img.width().max(img.height());
        if longest <= MAX_VISION_DIMENSION {
            return std::borrow::Cow::Borrowed(img);
        }
        let scale = f64::from(MAX_VISION_DIMENSION) / f64::from(longest);
        let width = (f64::from(img.width()) * scale).round().max(1.0) as u32;
        let height = (f64::from(img.height()) * scale).round().max(1.0) as u32;
        std::borrow::Cow::Owned(imageops::resize(
            img,
            width,
            height,
            imageops::FilterType::Lanczos3,
        ))
    }

    /// Build a device-RGB CGImage owning a copy of the pixel bytes for its
    /// lifetime — Vision may read them after this function returns.
    fn cg_image_from_rgb(img: &RgbImage) -> Result<CFRetained<CGImage>, OcrError> {
        let (w, h) = (img.width() as usize, img.height() as usize);
        let bytes: Box<[u8]> = img.as_raw().clone().into_boxed_slice();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes) as *mut c_void;

        unsafe extern "C-unwind" fn release(
            _info: *mut c_void,
            data: NonNull<c_void>,
            size: usize,
        ) {
            unsafe {
                let slice = std::ptr::slice_from_raw_parts_mut(data.as_ptr() as *mut u8, size);
                drop(Box::from_raw(slice));
            }
        }

        unsafe {
            let provider = CGDataProvider::with_data(std::ptr::null_mut(), ptr, len, Some(release))
                .ok_or_else(|| {
                    let slice = std::ptr::slice_from_raw_parts_mut(ptr as *mut u8, len);
                    drop(Box::from_raw(slice));
                    OcrError::Failed("CGDataProvider creation failed".into())
                })?;
            let space = CGColorSpace::new_device_rgb()
                .ok_or_else(|| OcrError::Failed("device RGB color space failed".into()))?;
            CGImage::new(
                w,
                h,
                8,
                24,
                w * 3,
                Some(&space),
                CGBitmapInfo(0),
                Some(&provider),
                std::ptr::null(),
                false,
                CGColorRenderingIntent::RenderingIntentDefault,
            )
            .ok_or_else(|| OcrError::Failed("CGImageCreate failed".into()))
        }
    }
}
