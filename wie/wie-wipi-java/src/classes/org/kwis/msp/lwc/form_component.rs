use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lwc::Component;

// class org.kwis.msp.lwc.FormComponent
#[java_class(name = "org/kwis/msp/lwc/FormComponent", extends = "org/kwis/msp/lwc/ContainerComponent", public)]
pub struct FormComponent;

#[java_methods]
impl FormComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("stub org.kwis.msp.lwc.FormComponent::<init>({this:?})");

        jvm.invoke_special(&this, "org/kwis/msp/lwc/ContainerComponent", "<init>", "()V", ())
            .await
    }

    #[method(constructor, public)]
    async fn init_with_orientation(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, vertical: bool) -> JvmResult<()> {
        tracing::debug!("stub org.kwis.msp.lwc.FormComponent::<init>({this:?}, {vertical})");

        jvm.invoke_special(&this, "org/kwis/msp/lwc/ContainerComponent", "<init>", "()V", ())
            .await
    }

    #[method(public)]
    async fn set_focus(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, component: ClassInstanceRef<Component>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.FormComponent::setFocus({this:?}, {component:?})");

        let count: i32 = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/ContainerComponent", "getComponentCount", "()I", ())
            .await?;
        for index in 0..count {
            let child: ClassInstanceRef<Component> = jvm
                .invoke_virtual(
                    &this,
                    "org/kwis/msp/lwc/ContainerComponent",
                    "getComponent",
                    "(I)Lorg/kwis/msp/lwc/Component;",
                    (index,),
                )
                .await?;
            if !child.is_null() && jvm.invoke_virtual(&child, "org/kwis/msp/lwc/Component", "hasFocus", "()Z", ()).await? {
                let _: () = jvm
                    .invoke_virtual(&child, "org/kwis/msp/lwc/Component", "focusNotify", "(Z)V", (false,))
                    .await?;
            }
        }

        jvm.invoke_virtual(&component, "org/kwis/msp/lwc/Component", "focusNotify", "(Z)V", (true,))
            .await
    }
}
