use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lcdui::Image;

// class com.ktf.kfc.GMenubarForm
#[java_class(name = "com/ktf/kfc/GMenubarForm", extends = "com/ktf/kfc/GFormBase")]
pub struct GMenubarForm;

#[java_methods]
impl GMenubarForm {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "com/ktf/kfc/GFormBase", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init_with_title(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, title: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::<init>({this:?}, {title:?})");

        let _: () = jvm
            .invoke_special(&this, "com/ktf/kfc/GFormBase", "<init>", "(Ljava/lang/String;)V", (title,))
            .await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init_with_title_icon(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        title: ClassInstanceRef<String>,
        icon: ClassInstanceRef<Image>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::<init>({this:?}, {title:?}, {icon:?})");

        let _: () = jvm
            .invoke_special(&this, "com/ktf/kfc/GFormBase", "<init>", "(Ljava/lang/String;)V", (title,))
            .await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init_with_title_path(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        title: ClassInstanceRef<String>,
        img_path: ClassInstanceRef<String>,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GMenubarForm::<init>({this:?}, {title:?}, {img_path:?})");

        let _: () = jvm
            .invoke_special(&this, "com/ktf/kfc/GFormBase", "<init>", "(Ljava/lang/String;)V", (title,))
            .await?;

        Ok(())
    }
}
