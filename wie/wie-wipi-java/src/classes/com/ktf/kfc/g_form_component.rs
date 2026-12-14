use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::{
    net::wie::ComponentState,
    org::kwis::msp::{lcdui::Display, lwc::Component},
};

// class com.ktf.kfc.GFormComponent: a form that places children at given bounds (미니게임패밀리,
// 미니고치). The shell it is shown in draws each child where it was placed (`net.wie.ShellCard`).
#[java_class(name = "com/ktf/kfc/GFormComponent", extends = "org/kwis/msp/lwc/FormComponent", public)]
pub struct GFormComponent;

#[java_methods]
impl GFormComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormComponent::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/FormComponent", "<init>", "()V", ()).await?;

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
        tracing::debug!("com.ktf.kfc.GFormComponent::<init>({this:?}, {x}, {y}, {width}, {height})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/FormComponent", "<init>", "()V", ()).await?;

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
        tracing::debug!("com.ktf.kfc.GFormComponent::<init>({this:?}, {disp:?}, {x}, {y}, {width}, {height})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/FormComponent", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[method(name = "addComponent", public)]
    async fn add_component_at(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GFormComponent::addComponent({this:?}, {component:?}, {x}, {y}, {width}, {height})");

        ComponentState::set_bounds(jvm, &component, [x, y, width, height]).await?;

        jvm.invoke_virtual(
            &this,
            "org/kwis/msp/lwc/ContainerComponent",
            "addComponent",
            "(Lorg/kwis/msp/lwc/Component;)I",
            (component,),
        )
        .await
    }
}
