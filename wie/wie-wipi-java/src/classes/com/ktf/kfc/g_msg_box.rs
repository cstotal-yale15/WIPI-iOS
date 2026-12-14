use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lcdui::Display;

// class com.ktf.kfc.GMsgBox: a message box is a form (강호동맞고2 links it beside GForm).
#[java_class(name = "com/ktf/kfc/GMsgBox", extends = "com/ktf/kfc/GForm", public)]
pub struct GMsgBox;

#[java_methods]
impl GMsgBox {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMsgBox::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "com/ktf/kfc/GForm", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn init_with_bounds(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMsgBox::<init>({this:?}, {x}, {y}, {width}, {height})");

        let _: () = jvm
            .invoke_special(&this, "com/ktf/kfc/GForm", "<init>", "(IIII)V", (x, y, width, height))
            .await?;

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[method(constructor, public)]
    async fn init_with_display(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        disp: ClassInstanceRef<Display>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMsgBox::<init>({this:?}, {disp:?}, {x}, {y}, {width}, {height})");

        let _: () = jvm
            .invoke_special(
                &this,
                "com/ktf/kfc/GForm",
                "<init>",
                "(Lorg/kwis/msp/lcdui/Display;IIII)V",
                (disp, x, y, width, height),
            )
            .await?;

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[method(constructor, public)]
    async fn init_with_display_flag(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        disp: ClassInstanceRef<Display>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flag: bool,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMsgBox::<init>({this:?}, {disp:?}, {x}, {y}, {width}, {height}, {flag})");

        let _: () = jvm
            .invoke_special(
                &this,
                "com/ktf/kfc/GForm",
                "<init>",
                "(Lorg/kwis/msp/lcdui/Display;IIIIZ)V",
                (disp, x, y, width, height, flag),
            )
            .await?;

        Ok(())
    }
}
