use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::{
    com::ktf::kfc::{GMenubarForm, GTextListener},
    org::kwis::msp::lwc::Component,
};

// class com.ktf.kfc.GTextField: the toolkit's text box, a TextFieldComponent placed on a form.
// 강호동맞고2 builds one at start (a name editor) and could not load without the class.
#[java_class(name = "com/ktf/kfc/GTextField", extends = "org/kwis/msp/lwc/TextFieldComponent", public)]
pub struct GTextField;

#[java_methods]
impl GTextField {
    #[method(constructor, public)]
    async fn init_on_form(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        form: ClassInstanceRef<GMenubarForm>,
        text: ClassInstanceRef<String>,
        constraint: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextField::<init>({this:?}, {form:?}, {text:?}, {constraint})");

        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/TextFieldComponent",
                "<init>",
                "(Ljava/lang/String;I)V",
                (text, constraint),
            )
            .await?;

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[method(constructor, public)]
    async fn init_on_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        parent: ClassInstanceRef<Component>,
        text: ClassInstanceRef<String>,
        constraint: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextField::<init>({this:?}, {parent:?}, {text:?}, {constraint}, {x}, {y}, {width}, {height})");

        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/TextFieldComponent",
                "<init>",
                "(Ljava/lang/String;I)V",
                (text, constraint),
            )
            .await?;

        Ok(())
    }

    /// The listener the field notifies. Nothing notifies yet and the field keeps no state of its own
    /// (titles subclass it), so each ask gets a fresh listener for a title to configure input modes
    /// on (`setIMEModes`).
    #[method(public)]
    async fn get_g_text_listener(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<GTextListener>> {
        tracing::debug!("com.ktf.kfc.GTextField::getGTextListener({this:?})");

        Ok(jvm.new_class("com/ktf/kfc/GTextListener", "()V", ()).await?.into())
    }

    #[method(public)]
    async fn set_g_text_listener(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<GTextListener>,
    ) -> JvmResult<()> {
        tracing::debug!("stub com.ktf.kfc.GTextField::setGTextListener({this:?}, {listener:?})");

        Ok(())
    }

    #[method(public)]
    async fn show_notify(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, shown: bool) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextField::showNotify({this:?}, {shown})");

        Ok(())
    }

    #[method(name = "move", public)]
    async fn r#move(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextField::move({this:?}, {x}, {y})");

        Ok(())
    }

    #[method(public)]
    async fn resize(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextField::resize({this:?}, {width}, {height})");

        Ok(())
    }
}
