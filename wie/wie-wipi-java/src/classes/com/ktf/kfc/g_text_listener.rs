use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::com::ktf::kfc::GTextField;

// class com.ktf.kfc.GTextListener: what a GTextField notifies of edits, and where a title sets
// the input modes the field offers. A title subclasses it or takes the field's own.
#[java_class(name = "com/ktf/kfc/GTextListener", public)]
pub struct GTextListener;

#[java_methods]
impl GTextListener {
    #[method(constructor, public)]
    async fn init(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextListener::<init>({this:?})");

        Ok(())
    }

    #[method(name = "setIMEModes", public)]
    async fn set_ime_modes(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, modes: ClassInstanceRef<Array<i32>>) -> JvmResult<()> {
        tracing::debug!("stub com.ktf.kfc.GTextListener::setIMEModes({this:?}, {modes:?})");

        Ok(())
    }

    #[method(public)]
    async fn text_changed(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, field: ClassInstanceRef<GTextField>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GTextListener::textChanged({this:?}, {field:?})");

        Ok(())
    }
}
