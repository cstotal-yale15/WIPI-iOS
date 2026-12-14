use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.ktf.kfc.GMenuBar: the soft-key bar of a GMenubarForm (미니게임패밀리 links it). Nothing
// documents its members; they are added as titles are seen to call them.
#[java_class(name = "com/ktf/kfc/GMenuBar", extends = "org/kwis/msp/lwc/Component", public)]
pub struct GMenuBar;

#[java_methods]
impl GMenuBar {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenuBar::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;

        Ok(())
    }
}
