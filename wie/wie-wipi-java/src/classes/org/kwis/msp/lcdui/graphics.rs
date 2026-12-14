use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, JavaChar, Jvm, Result as JvmResult};

use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_backend::canvas::{Color, encode_bmp_region};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Font as MidpFont, Graphics as MidpGraphics, Image as MidpImage};

use crate::classes::org::kwis::msp::lcdui::{Display, Font, Image};

// class org.kwis.msp.lcdui.Graphics
#[java_class(name = "org/kwis/msp/lcdui/Graphics", public)]
pub struct Graphics {
    #[field(private)]
    midpGraphics: ClassInstanceRef<MidpGraphics>,
    #[field(private)]
    alpha: i32,
    #[field(private)]
    strokeStyle: i32,
    #[field(private)]
    xorMode: bool,
}

#[allow(clippy::too_many_arguments)]
#[java_methods]
impl Graphics {
    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, display: ClassInstanceRef<Display>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::<init>({this:?})");

        let midp_display = Display::midp_display(jvm, &display).await?;
        let midp_graphics = jvm
            .new_class(
                "javax/microedition/lcdui/Graphics",
                "(Ljavax/microedition/lcdui/Display;)V",
                (midp_display,),
            )
            .await?;

        jvm.put_field(
            &mut this,
            "org/kwis/msp/lcdui/Graphics",
            "midpGraphics",
            "Ljavax/microedition/lcdui/Graphics;",
            midp_graphics,
        )
        .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "alpha", "I", 255).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I", 0).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", false).await?;

        Ok(())
    }

    #[method(constructor, private)]
    async fn init_with_midp_graphics(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        midp_graphics: ClassInstanceRef<MidpGraphics>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::<init>({this:?})");

        jvm.put_field(
            &mut this,
            "org/kwis/msp/lcdui/Graphics",
            "midpGraphics",
            "Ljavax/microedition/lcdui/Graphics;",
            midp_graphics,
        )
        .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "alpha", "I", 255).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I", 0).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", false).await?;

        Ok(())
    }

    #[method(public)]
    async fn get_font(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Font>> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getFont({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let midp_font: ClassInstanceRef<MidpFont> = jvm
            .invoke_virtual(
                &midp_graphics,
                "javax/microedition/lcdui/Graphics",
                "getFont",
                "()Ljavax/microedition/lcdui/Font;",
                (),
            )
            .await?;

        Ok(jvm
            .new_class("org/kwis/msp/lcdui/Font", "(Ljavax/microedition/lcdui/Font;)V", (midp_font,))
            .await?
            .into())
    }

    #[method(public)]
    async fn copy_area(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        dx: i32,
        dy: i32,
        sx: i32,
        sy: i32,
        w: i32,
        h: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::copyArea({this:?}, {dx}, {dy}, {sx}, {sy}, {w}, {h})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;

        // LEFT | TOP
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "copyArea",
            "(IIIIIII)V",
            (sx, sy, w, h, dx, dy, 4 | 16),
        )
        .await
    }

    #[method(public)]
    async fn set_color(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, color: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setColor({this:?}, {color})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (color,))
            .await
    }

    #[method(name = "setColor", public)]
    async fn set_color_by_rgb(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, r: i32, g: i32, b: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setColor({this:?}, {r}, {g}, {b})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setColor", "(III)V", (r, g, b))
            .await
    }

    #[method(public)]
    async fn set_font(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, font: ClassInstanceRef<Font>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setFont({this:?}, {font:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let midp_font = if font.is_null() {
            None.into()
        } else {
            Font::midp_font(jvm, &font).await?
        };

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "setFont",
            "(Ljavax/microedition/lcdui/Font;)V",
            (midp_font,),
        )
        .await
    }

    #[method(public)]
    async fn set_alpha(jvm: &Jvm, _context: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, alpha: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setAlpha({this:?}, {alpha})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setXORMode", "(Z)V", (false,))
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "alpha", "I", if alpha == 0 { 0 } else { 255 })
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", false).await?;

        Ok(())
    }

    #[method(public)]
    async fn fill_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::fillRect({this:?}, {x}, {y}, {width}, {height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "fillRect",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn fill_round_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        arc_width: i32,
        arc_height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::fillRoundRect({this:?}, {x}, {y}, {width}, {height}, {arc_width}, {arc_height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "fillRoundRect",
            "(IIIIII)V",
            (x, y, width, height, arc_width, arc_height),
        )
        .await
    }

    #[method(public)]
    async fn fill_arc(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        start_angle: i32,
        arc_angle: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::fillArc({this:?}, {x}, {y}, {width}, {height}, {start_angle}, {arc_angle})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "fillArc",
            "(IIIIII)V",
            (x, y, width, height, start_angle, arc_angle),
        )
        .await
    }

    #[method(public)]
    async fn fill_polygon(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x_points: ClassInstanceRef<Array<i32>>,
        y_points: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        tracing::warn!("stub org.kwis.msp.lcdui.Graphics::fillPolygon({this:?}, {x_points:?}, {y_points:?})");

        Ok(())
    }

    #[method(public)]
    async fn draw_line(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x1: i32, y1: i32, x2: i32, y2: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawLine({this:?}, {x1}, {y1}, {x2}, {y2})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawLine",
            "(IIII)V",
            (x1, y1, x2, y2),
        )
        .await
    }

    #[method(public)]
    async fn draw_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawRect({this:?}, {x}, {y}, {width}, {height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawRect",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn draw_round_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        arc_width: i32,
        arc_height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawRoundRect({this:?}, {x}, {y}, {width}, {height}, {arc_width}, {arc_height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawRoundRect",
            "(IIIIII)V",
            (x, y, width, height, arc_width, arc_height),
        )
        .await
    }

    #[method(public)]
    async fn draw_arc(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        start_angle: i32,
        arc_angle: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawArc({this:?}, {x}, {y}, {width}, {height}, {start_angle}, {arc_angle})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawArc",
            "(IIIIII)V",
            (x, y, width, height, start_angle, arc_angle),
        )
        .await
    }

    #[method(public)]
    async fn draw_polygon(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x_points: ClassInstanceRef<Array<i32>>,
        y_points: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        tracing::warn!("stub org.kwis.msp.lcdui.Graphics::drawPolygon({this:?}, {x_points:?}, {y_points:?})");

        Ok(())
    }

    #[method(public)]
    async fn draw_char(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        ch: JavaChar,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawChar({this:?}, {ch:?}, {x}, {y}, {anchor})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawChar",
            "(CIII)V",
            (ch, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn draw_chars(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        chars: ClassInstanceRef<Array<JavaChar>>,
        offset: i32,
        length: i32,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawChars({this:?}, {chars:?}, {offset}, {length}, {x}, {y}, {anchor})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawChars",
            "([CIIIII)V",
            (chars, offset, length, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn draw_string(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        string: ClassInstanceRef<String>,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawString({this:?}, {string:?}, {x}, {y}, {anchor})");

        if string.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "string is null").await);
        }

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawString",
            "(Ljava/lang/String;III)V",
            (string, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn draw_substring(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        string: ClassInstanceRef<String>,
        offset: i32,
        len: i32,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawSubstring({this:?}, {string:?}, {offset}, {len}, {x}, {y}, {anchor})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawSubstring",
            "(Ljava/lang/String;IIIII)V",
            (string, offset, len, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn draw_image(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        image: ClassInstanceRef<Image>,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawImage({this:?}, {image:?}, {x}, {y}, {anchor})");

        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image is null").await);
        }

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let midp_image = Image::midp_image(jvm, &image).await?;

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawImage",
            "(Ljavax/microedition/lcdui/Image;III)V",
            (midp_image, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn set_clip(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setClip({this:?}, {x}, {y}, {width}, {height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "setClip",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn clip_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::clipRect({this:?}, {x}, {y}, {width}, {height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "clipRect",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn get_color(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getColor({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getColor", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_blue_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getBlueComponent({this:?})");

        let color: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ()).await?;
        Ok(color & 0xff)
    }

    #[method(public)]
    async fn get_gray_scale(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getGrayScale({this:?})");

        let color: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ()).await?;
        Ok((((color >> 16) & 0xff) + ((color >> 8) & 0xff) + (color & 0xff)) / 3)
    }

    #[method(public)]
    async fn get_green_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getGreenComponent({this:?})");

        let color: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ()).await?;
        Ok((color >> 8) & 0xff)
    }

    #[method(public)]
    async fn get_red_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getRedComponent({this:?})");

        let color: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ()).await?;
        Ok((color >> 16) & 0xff)
    }

    #[method(public)]
    async fn get_stroke_style(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getStrokeStyle({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I").await
    }

    #[method(public)]
    async fn set_stroke_style(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, style: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setStrokeStyle({this:?}, {style})");

        if style != 0 && style != 1 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "invalid stroke style").await);
        }

        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I", style).await
    }

    #[method(public)]
    async fn get_clip_x(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getClipX({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getClipX", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_clip_y(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getClipY({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getClipY", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_clip_width(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getClipWidth({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getClipWidth", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_clip_height(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getClipHeight({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getClipHeight", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_translate_x(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getTranslateX({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_translate_y(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getTranslateY({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await
    }

    #[method(public)]
    async fn translate(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::translate({this:?}, {x}, {y})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "translate", "(II)V", (x, y))
            .await
    }

    #[method(public)]
    async fn set_pixel(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setPixel({this:?}, {x}, {y})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "drawLine", "(IIII)V", (x, y, x, y))
            .await
    }

    #[method(name = "setRGBPixels", public)]
    async fn set_rgb_pixels(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rgb_pixels: ClassInstanceRef<Array<i32>>,
        offset: i32,
        bpl: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setRGBPixels({this:?}, {x}, {y}, {width}, {height}, {rgb_pixels:?}, {offset}, {bpl})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;

        // The pixels are 0x00RRGGBB words and opaque, and `bpl` is the bytes one line takes — four a
        // pixel — as the specification names it (어스토니시아 draws its whole text this way, one
        // pixel at a time, and every pixel came out transparent).
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawRGB",
            "([IIIIIIIZ)V",
            (rgb_pixels, offset, bpl / 4, x, y, width, height, false),
        )
        .await
    }

    #[method(public)]
    async fn set_gray_scale(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::SetGrayScale({this:?}, {value})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setGrayScale", "(I)V", (value,))
            .await
    }

    #[method(name = "setXORMode", public)]
    async fn set_xor_mode(jvm: &Jvm, _context: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, xor_mode: bool) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setXORMode({this:?}, {xor_mode})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setXORMode", "(Z)V", (xor_mode,))
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", xor_mode).await
    }

    #[method(public)]
    async fn get_pixel(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getPixel({this:?}, {x}, {y})");

        let mut midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let image = MidpGraphics::image(jvm, &mut midp_graphics).await?;
        let backend_image = MidpImage::image(jvm, &image).await?;
        let translate_x: i32 = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;
        let Some(x) = x.checked_add(translate_x) else {
            return Ok(0);
        };
        let Some(y) = y.checked_add(translate_y) else {
            return Ok(0);
        };
        if x < 0 || y < 0 || x as u32 >= backend_image.width() || y as u32 >= backend_image.height() {
            return Ok(0);
        }

        let color = backend_image.get_pixel(x, y);
        Ok(((color.r as i32) << 16) | ((color.g as i32) << 8) | color.b as i32)
    }

    /// The target's pixels in the handset's own format, 16-bit RGB565 little-endian, `bytes_per_line`
    /// apart. (던파 격투가편 reads one pixel back to learn the format before it draws.)
    #[method(public)]
    async fn get_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        mut pixels: ClassInstanceRef<Array<i8>>,
        offset: i32,
        bytes_per_line: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getPixels({this:?}, {x}, {y}, {width}, {height}, {pixels:?}, {offset}, {bytes_per_line})");

        let colors = Self::read_region(jvm, &this, x, y, width, height).await?;
        let length = jvm.array_length(&pixels).await? as i64;
        for (index, color) in colors.into_iter().enumerate() {
            let Some(color) = color else { continue };
            let (row, column) = (index as i64 / width as i64, index as i64 % width as i64);
            let position = offset as i64 + row * bytes_per_line as i64 + column * 2;
            if position < 0 || position + 2 > length {
                continue;
            }
            let pixel = ((color.r as u16 >> 3) << 11) | ((color.g as u16 >> 2) << 5) | (color.b as u16 >> 3);
            let [low, high] = pixel.to_le_bytes();
            jvm.store_array(&mut pixels, position as usize, [low as i8, high as i8]).await?;
        }

        Ok(())
    }

    /// Draws pixels given in the handset's own format (16-bit RGB565 little-endian, `bytes_per_line`
    /// apart), as `setRGBPixels` does with colours.
    #[method(public)]
    async fn set_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        pixels: ClassInstanceRef<Array<i8>>,
        offset: i32,
        bytes_per_line: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setPixels({this:?}, {x}, {y}, {width}, {height}, {pixels:?}, {offset}, {bytes_per_line})");

        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let length = jvm.array_length(&pixels).await?;
        let bytes: Vec<i8> = jvm.load_array(&pixels, 0, length).await?;
        let mut argb = Vec::with_capacity((width * height) as usize);
        for row in 0..height as i64 {
            for column in 0..width as i64 {
                let position = offset as i64 + row * bytes_per_line as i64 + column * 2;
                let pixel = if position >= 0 && position + 2 <= length as i64 {
                    u16::from_le_bytes([bytes[position as usize] as u8, bytes[position as usize + 1] as u8])
                } else {
                    0
                };
                let (r, g, b) = ((pixel >> 11) as u32 & 0x1f, (pixel >> 5) as u32 & 0x3f, pixel as u32 & 0x1f);
                argb.push((0xff00_0000 | ((r << 3 | r >> 2) << 16) | ((g << 2 | g >> 4) << 8) | (b << 3 | b >> 2)) as i32);
            }
        }

        let mut rgb_pixels = jvm.instantiate_array("I", argb.len()).await?;
        jvm.store_array(&mut rgb_pixels, 0, argb).await?;
        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawRGB",
            "([IIIIIIIZ)V",
            (rgb_pixels, 0, width, x, y, width, height, false),
        )
        .await
    }

    /// The colours of a region of the drawing target, row by row, in the translated coordinates the
    /// other draws use; `None` outside the target.
    async fn read_region(jvm: &Jvm, this: &ClassInstanceRef<Self>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<Vec<Option<Color>>> {
        let mut midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(this, "org/kwis/msp/lcdui/Graphics", "midpGraphics", "Ljavax/microedition/lcdui/Graphics;")
            .await?;
        let image = MidpGraphics::image(jvm, &mut midp_graphics).await?;
        let backend_image = MidpImage::image(jvm, &image).await?;
        let translate_x: i32 = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;

        let (image_width, image_height) = (backend_image.width() as i64, backend_image.height() as i64);
        let mut colors = Vec::with_capacity((width.max(0) * height.max(0)) as usize);
        for row in 0..height.max(0) as i64 {
            for column in 0..width.max(0) as i64 {
                let (px, py) = (x as i64 + translate_x as i64 + column, y as i64 + translate_y as i64 + row);
                let inside = px >= 0 && py >= 0 && px < image_width && py < image_height;
                colors.push(inside.then(|| backend_image.get_pixel(px as i32, py as i32)));
            }
        }

        Ok(colors)
    }

    #[method(public)]
    async fn reset(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::reset({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "reset", "()V", ())
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "alpha", "I", 255).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I", 0).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", false).await?;

        Ok(())
    }

    #[method(public)]
    async fn get_alpha(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getAlpha({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lcdui/Graphics", "alpha", "I").await
    }

    #[method(name = "isXORMode", public)]
    async fn is_xor_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::isXORMode({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z").await
    }

    /// `Graphics.encodeImage(x, y, w, h)` is the BMP bytes of a region of what this Graphics draws
    /// on: a title keeps a portrait or a saved map and hands the bytes back to `Image.createImage`
    /// later. The specification's answer to a region that cannot be encoded is null, not a throw.
    #[method(public)]
    async fn encode_image(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::encodeImage({this:?}, {x}, {y}, {width}, {height})");

        let mut midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let image = MidpGraphics::image(jvm, &mut midp_graphics).await?;
        let backend_image = MidpImage::image(jvm, &image).await?;
        let translate_x: i32 = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;

        let (mut x, mut y) = (x as i64 + translate_x as i64, y as i64 + translate_y as i64);
        let (mut width, mut height) = (width as i64, height as i64);
        if x < 0 {
            width += x;
            x = 0;
        }
        if y < 0 {
            height += y;
            y = 0;
        }
        width = width.min(backend_image.width() as i64 - x);
        height = height.min(backend_image.height() as i64 - y);
        if width <= 0 || height <= 0 {
            return Ok(None.into());
        }

        let encoded = match encode_bmp_region(&*backend_image, x as u32, y as u32, width as u32, height as u32) {
            Ok(encoded) => encoded,
            Err(error) => return Err(jvm.exception("java/lang/RuntimeException", &alloc::format!("{error}")).await),
        };

        let mut data_array = jvm.instantiate_array("B", encoded.len()).await?;
        jvm.array_raw_buffer_mut(&mut data_array).await?.write(0, &encoded)?;

        Ok(data_array.into())
    }

    /// The target's colours as `0xAARRGGBB`, `bpl` ints apart.
    #[method(name = "getRGBPixels", public)]
    async fn get_rgb_pixels(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        mut pixels: ClassInstanceRef<Array<i32>>,
        offset: i32,
        bpl: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getRGBPixels({this:?}, {x}, {y}, {width}, {height}, {pixels:?}, {offset}, {bpl})");

        let colors = Self::read_region(jvm, &this, x, y, width, height).await?;
        let length = jvm.array_length(&pixels).await? as i64;
        for (index, color) in colors.into_iter().enumerate() {
            let Some(color) = color else { continue };
            let (row, column) = (index as i64 / width as i64, index as i64 % width as i64);
            // `bpl` is bytes per line, four a pixel, and a pixel is 0x00RRGGBB.
            let position = offset as i64 + row * (bpl / 4) as i64 + column;
            if position < 0 || position >= length {
                continue;
            }
            let value = ((color.r as u32) << 16) | ((color.g as u32) << 8) | color.b as u32;
            jvm.store_array(&mut pixels, position as usize, [value as i32]).await?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::ClassInstanceRef;
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::run_jvm_test;
    use wie_util::Result;

    use crate::{
        classes::org::kwis::msp::lcdui::{Font, Image},
        get_protos,
    };

    use super::Graphics;

    #[test]
    fn test_copy_area() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (4, 2))
                .await?;

            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                .await?;

            let colors = [0xff0000, 0x00ff00, 0x0000ff, 0x000000, 0xffff00, 0x00ffff, 0xff00ff, 0x000000];
            for (x, color) in colors.into_iter().enumerate() {
                let _: () = jvm
                    .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (color,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &graphics,
                        "org/kwis/msp/lcdui/Graphics",
                        "fillRect",
                        "(IIII)V",
                        ((x % 4) as i32, (x / 4) as i32, 1, 1),
                    )
                    .await?;
            }

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "copyArea", "(IIIIII)V", (1, 0, 0, 0, 3, 1))
                .await?;

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "translate", "(II)V", (1, 0))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setClip", "(IIII)V", (0, 0, 0, 0))
                .await?;
            let mut output = jvm.instantiate_array("I", 7).await?;
            jvm.store_array(&mut output, 0, [-1i32; 7]).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "getRGBPixels",
                    "(IIII[III)V",
                    (0, 0, 2, 2, output.clone(), 1, 12),
                )
                .await?;
            assert_eq!(
                jvm.load_array::<i32>(&output, 0, 7).await?,
                [-1, 0xff0000, 0x00ff00, -1, 0x00ffff, 0xff00ff, -1]
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setClip", "(IIII)V", (-1, 0, 4, 2))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "setRGBPixels",
                    "(IIII[III)V",
                    (-1, 0, 2, 2, output.clone(), 1, 12),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "getRGBPixels",
                    "(IIII[III)V",
                    (-1, 0, 2, 2, output.clone(), 1, 12),
                )
                .await?;
            assert_eq!(
                jvm.load_array::<i32>(&output, 0, 7).await?,
                [-1, 0xff0000, 0x00ff00, -1, 0x00ffff, 0xff00ff, -1]
            );

            Ok(())
        })
    }

    #[test]
    fn test_get_pixel_reads_the_backing_image_and_follows_translation() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (2, 1))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                .await?;

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (0x123456,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "fillRect", "(IIII)V", (0, 0, 1, 1))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (0x654321,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "fillRect", "(IIII)V", (1, 0, 1, 1))
                .await?;

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getPixel", "(II)I", (0, 0))
                    .await?,
                0x123456
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getPixel", "(II)I", (-1, 0))
                    .await?,
                0
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "translate", "(II)V", (1, 0))
                .await?;

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getPixel", "(II)I", (0, 0))
                    .await?,
                0x654321
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getPixel", "(II)I", (1, 0))
                    .await?,
                0
            );

            Ok(())
        })
    }

    #[test]
    fn test_null_text_and_font_arguments() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (1, 1))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                .await?;
            let string: ClassInstanceRef<String> = None.into();

            let font: ClassInstanceRef<Font> = None.into();
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "setFont",
                    "(Lorg/kwis/msp/lcdui/Font;)V",
                    (font,),
                )
                .await?;
            let font: ClassInstanceRef<Font> = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "getFont", "()Lorg/kwis/msp/lcdui/Font;", ())
                .await?;
            assert!(!Font::midp_font(&jvm, &font).await?.is_null());

            assert!(
                jvm.invoke_virtual::<_, ()>(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "drawString",
                    "(Ljava/lang/String;III)V",
                    (string, 0, 0, 0)
                )
                .await
                .is_err()
            );

            Ok(())
        })
    }

    #[test]
    fn test_alpha_stroke_xor_and_reset_state() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (2, 2))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                .await?;

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getAlpha", "()I", ())
                    .await?,
                255
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getStrokeStyle", "()I", ())
                    .await?,
                0
            );
            assert!(
                !jvm.invoke_virtual::<_, bool>(&graphics, "org/kwis/msp/lcdui/Graphics", "isXORMode", "()Z", ())
                    .await?
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setStrokeStyle", "(I)V", (1,))
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getStrokeStyle", "()I", ())
                    .await?,
                1
            );
            assert!(
                jvm.invoke_virtual::<_, ()>(&graphics, "org/kwis/msp/lcdui/Graphics", "setStrokeStyle", "(I)V", (2,))
                    .await
                    .is_err()
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getStrokeStyle", "()I", ())
                    .await?,
                1
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setXORMode", "(Z)V", (true,))
                .await?;
            assert!(
                jvm.invoke_virtual::<_, bool>(&graphics, "org/kwis/msp/lcdui/Graphics", "isXORMode", "()Z", ())
                    .await?
            );
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setAlpha", "(I)V", (0,))
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getAlpha", "()I", ())
                    .await?,
                0
            );
            assert!(
                !jvm.invoke_virtual::<_, bool>(&graphics, "org/kwis/msp/lcdui/Graphics", "isXORMode", "()Z", ())
                    .await?
            );
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setAlpha", "(I)V", (42,))
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getAlpha", "()I", ())
                    .await?,
                255
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (0x123456,))
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getRedComponent", "()I", ())
                    .await?,
                0x12
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getGreenComponent", "()I", ())
                    .await?,
                0x34
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getBlueComponent", "()I", ())
                    .await?,
                0x56
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getGrayScale", "()I", ())
                    .await?,
                0x34
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setStrokeStyle", "(I)V", (1,))
                .await?;
            let _: () = jvm.invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "reset", "()V", ()).await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ())
                    .await?,
                0
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getAlpha", "()I", ())
                    .await?,
                255
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getStrokeStyle", "()I", ())
                    .await?,
                0
            );
            assert!(
                !jvm.invoke_virtual::<_, bool>(&graphics, "org/kwis/msp/lcdui/Graphics", "isXORMode", "()Z", ())
                    .await?
            );

            Ok(())
        })
    }
}
