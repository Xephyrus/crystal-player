//! Layout helpers shared by views (video contain, etc.).

use gpui::{Bounds, Pixels, point, px, size};

/// Fits a media rectangle into `stage` using object-fit: contain, centered.
///
/// When `media_w` / `media_h` are non-positive, falls back to 16:9 so HWND attach
/// can proceed before `dwidth`/`dheight` arrive.
pub fn contain_bounds(stage: Bounds<Pixels>, media_w: f32, media_h: f32) -> Bounds<Pixels> {
    let stage_w = f32::from(stage.size.width).max(1.0);
    let stage_h = f32::from(stage.size.height).max(1.0);
    let aspect = if media_w > 0.0 && media_h > 0.0 {
        media_w / media_h
    } else {
        16.0 / 9.0
    };
    let stage_aspect = stage_w / stage_h;
    let (fit_w, fit_h) = if stage_aspect > aspect {
        let h = stage_h;
        (h * aspect, h)
    } else {
        let w = stage_w;
        (w, w / aspect)
    };
    let x = f32::from(stage.origin.x) + (stage_w - fit_w) * 0.5;
    let y = f32::from(stage.origin.y) + (stage_h - fit_h) * 0.5;
    Bounds {
        origin: point(px(x), px(y)),
        size: size(px(fit_w.max(1.0)), px(fit_h.max(1.0))),
    }
}

/// Convenience: contain using optional decoded video pixels.
pub fn contain_video_bounds(
    stage: Bounds<Pixels>,
    video_size: Option<(u32, u32)>,
) -> Bounds<Pixels> {
    let (w, h) = video_size
        .filter(|(w, h)| *w > 0 && *h > 0)
        .map(|(w, h)| (w as f32, h as f32))
        .unwrap_or((16.0, 9.0));
    contain_bounds(stage, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Point, Size};

    fn stage(w: f32, h: f32) -> Bounds<Pixels> {
        Bounds {
            origin: Point::default(),
            size: Size {
                width: px(w),
                height: px(h),
            },
        }
    }

    #[test]
    fn should_letterbox_widescreen_in_square_stage() {
        let fitted = contain_bounds(stage(280.0, 280.0), 1920.0, 1080.0);
        let w = f32::from(fitted.size.width);
        let h = f32::from(fitted.size.height);
        // Square stage is narrower than 16:9 → width fills, letterbox top/bottom.
        assert!((w - 280.0).abs() < 1.0);
        assert!((h - 157.5).abs() < 1.0);
        assert!((w / h - 16.0 / 9.0).abs() < 0.01);
    }

    #[test]
    fn should_pillarbox_tall_video_in_wide_stage() {
        let fitted = contain_bounds(stage(640.0, 360.0), 9.0, 16.0);
        let w = f32::from(fitted.size.width);
        let h = f32::from(fitted.size.height);
        assert!((w / h - 9.0 / 16.0).abs() < 0.01);
        assert!((h - 360.0).abs() < 1.0);
    }

    #[test]
    fn should_default_to_sixteen_nine_when_size_unknown() {
        let fitted = contain_video_bounds(stage(320.0, 180.0), None);
        assert!((f32::from(fitted.size.width) - 320.0).abs() < 1.0);
        assert!((f32::from(fitted.size.height) - 180.0).abs() < 1.0);
    }
}
