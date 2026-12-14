use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;
use wie_jvm_support::WieJvmContext;

use crate::classes::{
    net::wie::{ComponentState, ShellCard},
    org::kwis::msp::lwc::Component,
};

// class org.kwis.msp.lwc.ShellComponent
#[java_class(name = "org/kwis/msp/lwc/ShellComponent", extends = "org/kwis/msp/lwc/ContainerComponent", public)]
pub struct ShellComponent;

#[java_methods]
impl ShellComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("stub org.kwis.msp.lwc.ShellComponent::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn init_with_size(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("stub org.kwis.msp.lwc.ShellComponent::<init>({this:?}, {x}, {y}, {width}, {height})");

        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/ContainerComponent", "<init>", "()V", ())
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn set_work_component(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
    ) -> JvmResult<()> {
        tracing::warn!("stub org.kwis.msp.lwc.ShellComponent::setWorkComponent({this:?}, {component:?})");

        Ok(())
    }

    /// Puts the shell on screen on a card of its own (`net.wie.ShellCard`), which draws it through
    /// its own `paint` and hands it the keys. 학교가는길's whole game is a shell.
    #[method(public)]
    async fn show(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::show({this:?})");

        ShellCard::show(jvm, &this).await
    }

    #[method(public)]
    async fn hide(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::hide({this:?})");

        ShellCard::hide(jvm, &this).await
    }

    #[method(public)]
    async fn service_repaints(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::serviceRepaints({this:?})");

        let card = ShellCard::card_of(jvm, &this).await?;
        if card.is_null() {
            return Ok(());
        }

        jvm.invoke_virtual(&card, "org/kwis/msp/lcdui/Card", "serviceRepaints", "()V", ()).await
    }

    /// Lays the children out again after they changed; nothing is laid out here (미니고치 calls it
    /// on its form at start).
    #[method(public)]
    async fn layout(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::layout({this:?})");

        Ok(())
    }

    /// Whether the shell is on screen (미니고치 asks before showing its form).
    #[method(public)]
    async fn is_shown(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::isShown({this:?})");

        Ok(!ShellCard::card_of(jvm, &this).await?.is_null())
    }

    /// The title string the shell shows above its components.
    #[method(public)]
    async fn set_title(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, title: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ShellComponent::setTitle({this:?}, {title:?})");

        ComponentState::set_text(jvm, &this, title).await
    }
}
