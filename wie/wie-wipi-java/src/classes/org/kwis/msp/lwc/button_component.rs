use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Object, String};

use wie_jvm_support::WieJvmContext;

use crate::classes::{
    net::wie::ComponentState,
    org::kwis::msp::{lcdui::Image, lwc::ActionListener},
};

// class org.kwis.msp.lwc.ButtonComponent: a labelled (or pictured) button that reports presses to
// an ActionListener. The shell it is shown in draws it and presses it (`net.wie.ShellCard`); its
// label and listener are kept beside it (`net.wie.ComponentState`), because titles subclass it and
// their fields follow the SDK's layout; so is its picture.
#[java_class(name = "org/kwis/msp/lwc/ButtonComponent", extends = "org/kwis/msp/lwc/Component", public)]
pub struct ButtonComponent;

#[java_methods]
impl ButtonComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn init_with_label(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        label: ClassInstanceRef<String>,
        image: ClassInstanceRef<Image>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::<init>({this:?}, {label:?}, {image:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        ComponentState::set_text(jvm, &this, label).await?;
        ComponentState::set_image(jvm, &this, image).await?;

        Ok(())
    }

    #[method(public)]
    async fn set_string(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, label: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::setString({this:?}, {label:?})");

        ComponentState::set_text(jvm, &this, label).await
    }

    #[method(public)]
    async fn get_string(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::getString({this:?})");

        ComponentState::text(jvm, &this).await
    }

    #[method(public)]
    async fn set_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::setImage({this:?}, {image:?})");

        ComponentState::set_image(jvm, &this, image).await
    }

    #[method(public)]
    async fn get_image(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image>> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::getImage({this:?})");

        ComponentState::image(jvm, &this).await
    }

    #[method(public)]
    async fn set_action_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<ActionListener>,
        data: ClassInstanceRef<Object>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ButtonComponent::setActionListener({this:?}, {listener:?}, {data:?})");

        ComponentState::set_listener(jvm, &this, listener, data).await
    }
}
