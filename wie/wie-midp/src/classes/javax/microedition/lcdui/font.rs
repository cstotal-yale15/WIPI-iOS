use alloc::string::String as RustString;

use jvm::{Array, ClassInstanceRef, JavaChar, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_backend::canvas::string_width;
use wie_jvm_support::WieJvmContext;

// The point size the glyphs are drawn at and the line height, for SIZE_SMALL, SIZE_MEDIUM and
// SIZE_LARGE. WIPI/MIDP feature phones render SIZE_MEDIUM at roughly this size on a 240x320 screen.
const DEFAULT_SIZES: [(f32, i32); 3] = [(8.0, 10), (10.0, Font::HEIGHT), (13.0, 16)];

// class javax.microedition.lcdui.Font
#[java_class(name = "javax/microedition/lcdui/Font", public, final)]
pub struct Font {
    #[field(public, static, final)]
    FACE_SYSTEM: i32,
    #[field(public, static, final)]
    FACE_MONOSPACE: i32,
    #[field(public, static, final)]
    FACE_PROPORTIONAL: i32,
    #[field(public, static, final)]
    STYLE_PLAIN: i32,
    #[field(public, static, final)]
    STYLE_BOLD: i32,
    #[field(public, static, final)]
    STYLE_ITALIC: i32,
    #[field(public, static, final)]
    STYLE_UNDERLINED: i32,
    #[field(public, static, final)]
    SIZE_SMALL: i32,
    #[field(public, static, final)]
    SIZE_MEDIUM: i32,
    #[field(public, static, final)]
    SIZE_LARGE: i32,
    #[field(private, static)]
    defaultFont: ClassInstanceRef<Self>,
    // instance state: the point size the glyphs are drawn at and the line height
    #[field(private)]
    pointSize: f32,
    #[field(private)]
    height: i32,
}

#[java_methods]
impl Font {
    pub const HEIGHT: i32 = 12;

    /// Where the baseline lies below the top of a line of the given height.
    pub fn baseline_position(height: i32) -> i32 {
        // the bundled font keeps a sixth of its cell below the baseline
        (height * 5 + 3) / 6
    }

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Font::<clinit>");

        jvm.put_static_field("javax/microedition/lcdui/Font", "FACE_SYSTEM", "I", 0).await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "FACE_MONOSPACE", "I", 32).await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "FACE_PROPORTIONAL", "I", 64)
            .await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "STYLE_PLAIN", "I", 0).await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "STYLE_BOLD", "I", 1).await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "STYLE_ITALIC", "I", 2).await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "STYLE_UNDERLINED", "I", 4).await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "SIZE_MEDIUM", "I", 0).await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "SIZE_SMALL", "I", 8).await?;
        jvm.put_static_field("javax/microedition/lcdui/Font", "SIZE_LARGE", "I", 16).await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Font>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Font::<init>({this:?})");

        let (point_size, height) = Self::sizes(jvm).await?[1];
        jvm.put_field(&mut this, "javax/microedition/lcdui/Font", "pointSize", "F", point_size)
            .await?;
        jvm.put_field(&mut this, "javax/microedition/lcdui/Font", "height", "I", height).await?;

        Ok(())
    }

    #[method(public)]
    async fn get_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::getHeight({this:?})");

        jvm.get_field(&this, "javax/microedition/lcdui/Font", "height", "I").await
    }

    #[method(public)]
    async fn get_baseline_position(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::getBaselinePosition({this:?})");

        let height: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "height", "I").await?;

        Ok(Self::baseline_position(height))
    }

    #[method(public, static)]
    async fn get_default_font(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("javax.microedition.lcdui.Font::getDefaultFont");

        // every Graphics starts out with it, so there is one instance
        let default_font: ClassInstanceRef<Self> = jvm
            .get_static_field("javax/microedition/lcdui/Font", "defaultFont", "Ljavax/microedition/lcdui/Font;")
            .await?;
        if !default_font.is_null() {
            return Ok(default_font);
        }

        let default_font: ClassInstanceRef<Self> = jvm.new_class("javax/microedition/lcdui/Font", "()V", []).await?.into();
        jvm.put_static_field(
            "javax/microedition/lcdui/Font",
            "defaultFont",
            "Ljavax/microedition/lcdui/Font;",
            default_font.clone(),
        )
        .await?;

        Ok(default_font)
    }

    #[method(public, static)]
    async fn get_font(jvm: &Jvm, _: &mut WieJvmContext, face: i32, style: i32, size: i32) -> JvmResult<ClassInstanceRef<Font>> {
        tracing::debug!("javax.microedition.lcdui.Font::getFont({face}, {style}, {size})");

        let [small, medium, large] = Self::sizes(jvm).await?;
        let (point_size, height) = match size {
            8 => small,
            16 => large,
            _ => medium,
        };

        let mut instance: ClassInstanceRef<Font> = jvm.new_class("javax/microedition/lcdui/Font", "()V", []).await?.into();
        jvm.put_field(&mut instance, "javax/microedition/lcdui/Font", "pointSize", "F", point_size)
            .await?;
        jvm.put_field(&mut instance, "javax/microedition/lcdui/Font", "height", "I", height)
            .await?;

        Ok(instance)
    }

    #[method(name = "getFont", public, static)]
    async fn get_font_by_specifier(jvm: &Jvm, _: &mut WieJvmContext, font_specifier: i32) -> JvmResult<ClassInstanceRef<Font>> {
        tracing::warn!("stub javax.microedition.lcdui.Font::getFont({font_specifier})");

        jvm.invoke_static("javax/microedition/lcdui/Font", "getDefaultFont", "()Ljavax/microedition/lcdui/Font;", ())
            .await
    }

    #[method(public)]
    async fn get_face(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Font::getFace({this:?})");

        Ok(0) // FACE_SYSTEM
    }

    #[method(public)]
    async fn get_style(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Font::getStyle({this:?})");

        Ok(0) // STYLE_PLAIN
    }

    #[method(public)]
    async fn get_size(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::getSize({this:?})");

        let point_size: f32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "pointSize", "F").await?;
        let [(small, _), _, (large, _)] = Self::sizes(jvm).await?;

        // SIZE_SMALL=8, SIZE_MEDIUM=0, SIZE_LARGE=16
        Ok(if point_size == small {
            8
        } else if point_size == large {
            16
        } else {
            0
        })
    }

    #[method(public)]
    async fn is_plain(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::warn!("stub javax.microedition.lcdui.Font::isPlain({this:?})");

        Ok(true)
    }

    #[method(public)]
    async fn is_bold(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::warn!("stub javax.microedition.lcdui.Font::isBold({this:?})");

        Ok(false)
    }

    #[method(public)]
    async fn is_italic(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::warn!("stub javax.microedition.lcdui.Font::isItalic({this:?})");

        Ok(false)
    }

    #[method(public)]
    async fn is_underlined(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::warn!("stub javax.microedition.lcdui.Font::isUnderlined({this:?})");

        Ok(false)
    }

    #[method(public)]
    async fn string_width(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, string: ClassInstanceRef<String>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::stringWidth({this:?}, {string:?})");

        let point_size: f32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "pointSize", "F").await?;
        let string = JavaLangString::to_rust_string(jvm, &string).await?;

        Ok(string_width(context.system().platform().font(), &string, point_size) as _)
    }

    #[method(public)]
    async fn substring_width(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        string: ClassInstanceRef<String>,
        offset: i32,
        len: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::substringWidth({this:?}, {string:?}, {offset}, {len})");

        let point_size: f32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "pointSize", "F").await?;
        let string = JavaLangString::to_rust_string(jvm, &string).await?;
        let substring = string.chars().skip(offset as usize).take(len as usize).collect::<RustString>();

        Ok(string_width(context.system().platform().font(), &substring, point_size) as _)
    }

    #[method(public)]
    async fn char_width(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, char: JavaChar) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::charWidth({this:?}, {char})");

        let point_size: f32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "pointSize", "F").await?;
        let string = RustString::from_utf16(&[char]).unwrap();

        Ok(string_width(context.system().platform().font(), &string, point_size) as _)
    }

    #[method(public)]
    async fn chars_width(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        chars: ClassInstanceRef<Array<JavaChar>>,
        offset: i32,
        len: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Font::charsWidth({this:?}, {chars:?}, {offset}, {len})");

        let point_size: f32 = jvm.get_field(&this, "javax/microedition/lcdui/Font", "pointSize", "F").await?;
        let chars = jvm.load_array(&chars, offset as _, len as _).await?;
        let string = RustString::from_utf16(&chars).unwrap();

        Ok(string_width(context.system().platform().font(), &string, point_size) as _)
    }

    /// The point size and line height of SIZE_SMALL, SIZE_MEDIUM and SIZE_LARGE. A platform whose
    /// handsets set text in other sizes lists its own in the `wie.midp.font.sizes` system property
    /// as three comma-separated `points:height` entries.
    async fn sizes(jvm: &Jvm) -> JvmResult<[(f32, i32); 3]> {
        let key = JavaLangString::from_rust_string(jvm, "wie.midp.font.sizes").await?;
        let value: ClassInstanceRef<String> = jvm
            .invoke_static("java/lang/System", "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", (key,))
            .await?;
        if value.is_null() {
            return Ok(DEFAULT_SIZES);
        }

        let value = JavaLangString::to_rust_string(jvm, &value).await?;
        let mut sizes = DEFAULT_SIZES;
        for (size, entry) in sizes.iter_mut().zip(value.split(',')) {
            if let Some((point_size, height)) = entry.split_once(':')
                && let (Ok(point_size), Ok(height)) = (point_size.trim().parse(), height.trim().parse())
            {
                *size = (point_size, height);
            }
        }

        Ok(sizes)
    }
}
