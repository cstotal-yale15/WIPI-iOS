use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class com.ktf.kfc.GFormBase
#[java_class(name = "com/ktf/kfc/GFormBase", extends = "com/ktf/kfc/GForm")]
pub struct GFormBase;

#[java_methods]
impl GFormBase {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "com/ktf/kfc/GForm", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init_with_title(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, title: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormBase::<init>({this:?}, {title:?})");

        let _: () = jvm
            .invoke_special(&this, "com/ktf/kfc/GForm", "<init>", "(Ljava/lang/String;)V", (title,))
            .await?;

        Ok(())
    }
}
