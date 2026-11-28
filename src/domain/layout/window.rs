//! Window geometry shared by the desktop backends, in logical pixels.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameEdge {
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
    TopLeft,
}

/// A narrow resize strip, with longer corner targets. Interior clicks pass through.
pub fn resize_edge(x: f32, y: f32, width: f32, height: f32) -> Option<FrameEdge> {
    if !(0. ..width).contains(&x) || !(0. ..height).contains(&y) {
        return None;
    }
    let (left, right, top, bottom) = (x < 6., x >= width - 6., y < 6., y >= height - 6.);
    Some(if x < 12. && y < 12. {
        FrameEdge::TopLeft
    } else if x >= width - 12. && y < 12. {
        FrameEdge::TopRight
    } else if x < 12. && y >= height - 12. {
        FrameEdge::BottomLeft
    } else if x >= width - 12. && y >= height - 12. {
        FrameEdge::BottomRight
    } else if left {
        FrameEdge::Left
    } else if right {
        FrameEdge::Right
    } else if top {
        FrameEdge::Top
    } else if bottom {
        FrameEdge::Bottom
    } else {
        return None;
    })
}

/// Leave desktop space around the restored window, even on a small display.
pub fn restore_size(width: f32, height: f32) -> (f32, f32) {
    ((width * 0.86).min(1280.), (height * 0.86).min(820.))
}

pub fn minimum_size(width: f32, height: f32) -> (f32, f32) {
    ((width * 0.75).min(900.), (height * 0.75).min(600.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_edge_and_corner_can_be_resized_without_stealing_content_clicks() {
        for (x, y, expected) in [
            (1., 1., FrameEdge::TopLeft),
            (799., 1., FrameEdge::TopRight),
            (799., 599., FrameEdge::BottomRight),
            (1., 599., FrameEdge::BottomLeft),
            (400., 1., FrameEdge::Top),
            (799., 300., FrameEdge::Right),
            (400., 599., FrameEdge::Bottom),
            (1., 300., FrameEdge::Left),
            (10., 1., FrameEdge::TopLeft),
        ] {
            assert_eq!(resize_edge(x, y, 800., 600.), Some(expected));
        }
        for (x, y) in [
            (6., 100.),
            (100., 6.),
            (400., 300.),
            (-1., 10.),
            (800., 10.),
        ] {
            assert_eq!(resize_edge(x, y, 800., 600.), None);
        }
    }

    #[test]
    fn restored_windows_and_minimum_sizes_fit_small_and_large_displays() {
        assert_eq!(restore_size(1920., 1080.), (1280., 820.));
        let (width, height) = restore_size(800., 480.);
        assert!((width - 688.).abs() < 0.01 && (height - 412.8).abs() < 0.01);
        assert_eq!(minimum_size(800., 480.), (600., 360.));
        assert_eq!(minimum_size(3840., 2160.), (900., 600.));
    }
}
