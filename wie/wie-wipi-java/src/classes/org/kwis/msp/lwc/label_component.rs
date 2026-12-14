use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::{net::wie::ComponentState, org::kwis::msp::lcdui::Image};

// class org.kwis.msp.lwc.LabelComponent
#[java_class(name = "org/kwis/msp/lwc/LabelComponent", extends = "org/kwis/msp/lwc/Component")]
pub struct LabelComponent;

#[java_methods]
impl LabelComponent {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init_with_string(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, str: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::<init>({this:?}, {str:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        ComponentState::set_text(jvm, &this, str).await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init_with_string_image(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        str: ClassInstanceRef<String>,
        img: ClassInstanceRef<Image>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::<init>({this:?}, {str:?}, {img:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        ComponentState::set_text(jvm, &this, str).await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init_with_string_resource(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        str: ClassInstanceRef<String>,
        img_string: ClassInstanceRef<String>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.LabelComponent::<init>({this:?}, {str:?}, {img_string:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        ComponentState::set_text(jvm, &this, str).await?;

        Ok(())
    }
}
