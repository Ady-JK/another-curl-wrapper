use acw::domain::appearance::font_previews::PreviewKey;
use core_foundation::{
    attributed_string::CFMutableAttributedString,
    base::{CFRange, TCFType},
    boolean::CFBoolean,
    dictionary::CFDictionary,
    set::CFSet,
    string::CFString,
};
use core_graphics::{
    base::{kCGBitmapByteOrder32Big, kCGImageAlphaPremultipliedLast},
    color_space::CGColorSpace,
    context::CGContext,
};
use core_text::{
    font::{CTFont, kCTFontSystemFontType, new_from_descriptor, new_ui_font_for_language},
    font_descriptor::{
        CTFontDescriptor, CTFontDescriptorCreateMatchingFontDescriptor, kCTFontFamilyNameAttribute,
        new_from_attributes,
    },
    line::CTLine,
    string_attributes::{kCTFontAttributeName, kCTForegroundColorFromContextAttributeName},
};
pub(crate) const WIDTH: f32 = 96.;
pub(crate) const HEIGHT: f32 = 28.;
pub(crate) struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}
// Match the aliases in pinned GPUI 0.2.2 instead of accepting CoreText's
// silent Times fallback for an unknown name.
fn preview_font(name: &str, size: f64) -> Option<CTFont> {
    if matches!(name, ".SystemUIFont" | ".AppleSystemUIFont") {
        return Some(new_ui_font_for_language(kCTFontSystemFontType, size, None));
    }
    let mapped = match name {
        ".ZedMono" | "Zed Plex Mono" => "Lilex",
        ".ZedSans" | "Zed Plex Sans" => "IBM Plex Sans",
        _ => name,
    };
    let exact = |name: &str| {
        // A mandatory family match prevents CoreText silently substituting Times.
        let family = unsafe { CFString::wrap_under_get_rule(kCTFontFamilyNameAttribute) };
        let attributes =
            CFDictionary::from_CFType_pairs(&[(family.clone(), CFString::new(name).as_CFType())]);
        let descriptor = new_from_attributes(&attributes);
        let mandatory = CFSet::from_slice(&[family.as_CFType()]);
        let matched = unsafe {
            CTFontDescriptorCreateMatchingFontDescriptor(
                descriptor.as_concrete_TypeRef(),
                mandatory.as_concrete_TypeRef(),
            )
        };
        if matched.is_null() {
            None
        } else {
            let descriptor = unsafe { CTFontDescriptor::wrap_under_create_rule(matched) };
            Some(new_from_descriptor(&descriptor, size))
        }
    };
    exact(mapped).or_else(|| {
        (mapped != name)
            .then(|| {
                ["Lilex", "IBM Plex Sans", "Helvetica"]
                    .into_iter()
                    .find_map(exact)
            })
            .flatten()
    })
}
/// Called only by a background worker. All CoreText/Quartz objects stay on it.
pub(crate) fn render(key: &PreviewKey) -> Option<Bitmap> {
    let scale = key.scale() as f64;
    if !(1. ..=4.).contains(&scale) {
        return None;
    }
    let font = preview_font(&key.font, 16.)?;
    let mut text = CFMutableAttributedString::new();
    text.replace_str(&CFString::new("Aa 123"), CFRange::init(0, 0));
    let range = CFRange::init(0, text.char_len());
    // These framework constants are immutable CFString references. Attribute
    // ownership is retained by the attributed string while the line is drawn.
    unsafe {
        text.set_attribute(range, kCTFontAttributeName, &font);
        text.set_attribute(
            range,
            kCTForegroundColorFromContextAttributeName,
            &CFBoolean::true_value(),
        );
    }
    let line = CTLine::new_with_attributed_string(text.as_concrete_TypeRef().cast());
    let metrics = line.get_typographic_bounds();
    if !metrics.width.is_finite() || metrics.width <= 0. {
        return None;
    }
    let width = (WIDTH as f64 * scale).ceil() as usize;
    let height = (HEIGHT as f64 * scale).ceil() as usize;
    let mut context = CGContext::create_bitmap_context(
        None,
        width,
        height,
        8,
        width * 4,
        &CGColorSpace::create_device_rgb(),
        kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big,
    );
    context.data().fill(0);
    context.set_should_antialias(true);
    context.set_should_smooth_fonts(false);
    let [r, g, b, a] = key.rgba.to_be_bytes().map(|c| c as f64 / 255.);
    context.set_rgb_fill_color(r, g, b, a);
    // Scale the context, not the point size: preserve optical-size font choices.
    context.scale(scale, scale);
    let fit = ((WIDTH as f64 - 4.) / metrics.width)
        .min((HEIGHT as f64 - 4.) / (metrics.ascent + metrics.descent))
        .min(1.);
    context.scale(fit, fit);
    let baseline =
        ((HEIGHT as f64 / fit - metrics.ascent - metrics.descent) / 2. + metrics.descent).max(0.);
    context.set_text_position(WIDTH as f64 / fit - metrics.width - 2., baseline);
    line.draw(&context);
    // Quartz emits premultiplied RGBA. GPUI RenderImage expects straight BGRA.
    let mut bgra = context.data().to_vec();
    for pixel in bgra.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        if pixel[3] > 0 {
            let alpha = pixel[3] as f32 / 255.;
            for channel in &mut pixel[..3] {
                *channel = (*channel as f32 / alpha).round().min(255.) as u8;
            }
        }
    }
    Some(Bitmap {
        width: width as u32,
        height: height as u32,
        bgra,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_previews_resolve_system_aliases_and_preserve_family_differences() {
        assert!(preview_font("__acw_missing_font_fixture__", 16.).is_none());
        let system = preview_font(".SystemUIFont", 16.).unwrap();
        assert_eq!(
            system.family_name(),
            new_ui_font_for_language(kCTFontSystemFontType, 16., None).family_name()
        );
        let a = render(&PreviewKey::new("Menlo", 2., 0xe2e5e9ff).unwrap()).unwrap();
        let b = render(&PreviewKey::new("Georgia", 2., 0xe2e5e9ff).unwrap()).unwrap();
        assert_ne!(a.bgra, b.bgra);
    }
    #[test]
    fn native_previews_have_retina_pixels_and_straight_bgra_ink() {
        std::thread::spawn(|| {
            for scale in [1., 2., 4.] {
                let bitmap = render(&PreviewKey::new("Menlo", scale, 0xe24020ff).unwrap()).unwrap();
                assert_eq!(
                    (bitmap.width, bitmap.height),
                    ((WIDTH * scale) as u32, (HEIGHT * scale) as u32)
                );
                assert_eq!(
                    bitmap.bgra.len(),
                    bitmap.width as usize * bitmap.height as usize * 4
                );
                let ink = bitmap
                    .bgra
                    .chunks_exact(4)
                    .filter(|p| p[3] > 200)
                    .collect::<Vec<_>>();
                assert!(ink.len() > 20);
                assert!(ink.iter().all(|p| p[2] > 180 && p[0] < 60));
                assert!(bitmap.bgra.chunks_exact(4).any(|p| p[3] == 0));
            }
        })
        .join()
        .unwrap();
    }
}
