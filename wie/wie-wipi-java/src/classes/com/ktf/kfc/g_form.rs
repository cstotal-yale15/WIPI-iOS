use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lcdui::Display;

// class com.ktf.kfc.GForm: the vendor widget toolkit's window, a shell with children. Nothing
// draws a widget UI here; the methods keep their contract so a title that opens a form (a name
// editor, a message box) continues. `doModal` shows the form and waits for it to be dismissed:
// nothing presents it and nobody dismisses it, so it closes at once and answers zero, what a
// dialog closed without a choice answers.
#[java_class(name = "com/ktf/kfc/GForm", extends = "org/kwis/msp/lwc/ShellComponent", public)]
pub struct GForm;

#[java_methods]
impl GForm {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init_with_title(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, title: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::<init>({this:?}, {title:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "()V", ()).await?;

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
        tracing::debug!("com.ktf.kfc.GForm::<init>({this:?}, {x}, {y}, {width}, {height})");

        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "(IIII)V", (x, y, width, height))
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
        tracing::debug!("com.ktf.kfc.GForm::<init>({this:?}, {disp:?}, {x}, {y}, {width}, {height})");

        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "(IIII)V", (x, y, width, height))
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
        tracing::debug!("com.ktf.kfc.GForm::<init>({this:?}, {disp:?}, {x}, {y}, {width}, {height}, {flag})");

        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "(IIII)V", (x, y, width, height))
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn do_modal(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub com.ktf.kfc.GForm::doModal({this:?}): nothing presents the form, closing it at once");

        Ok(0)
    }

    #[method(public)]
    async fn show(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("stub com.ktf.kfc.GForm::show({this:?})");

        Ok(())
    }

    #[method(public)]
    async fn hide(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("stub com.ktf.kfc.GForm::hide({this:?})");

        Ok(())
    }

    /// Nothing presents a form, so none is shown. (Titles subclass GForm, so it keeps no state of
    /// its own: their fields follow the SDK's layout.)
    #[method(public)]
    async fn is_shown(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GForm::isShown({this:?})");

        Ok(false)
    }

    #[method(public)]
    async fn show_notify(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, shown: bool) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::showNotify({this:?}, {shown})");

        Ok(())
    }

    #[method(public)]
    async fn layout(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::layout({this:?})");

        Ok(())
    }

    #[method(name = "move", public)]
    async fn r#move(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::move({this:?}, {x}, {y})");

        Ok(())
    }

    #[method(public)]
    async fn resize(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::resize({this:?}, {width}, {height})");

        Ok(())
    }

    #[method(public)]
    async fn set_transparent(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, transparent: bool) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::setTransparent({this:?}, {transparent})");

        Ok(())
    }

    #[method(public)]
    async fn set_plugin_layer(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, layer: i32, position: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GForm::setPluginLayer({this:?}, {layer}, {position})");

        Ok(())
    }

    #[method(public)]
    async fn get_plugin_position(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, layer: i32) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GForm::getPluginPosition({this:?}, {layer})");

        Ok(0)
    }
}
