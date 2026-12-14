use alloc::string::String as RustString;

use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::{lcdui::Graphics, lwc::Component};

// Values from the WIPI Java API field list. javac inlines them into callers, so
// they are the contract even though titles never read the fields themselves.
const TYPE_NONE: i32 = 0;
const TYPE_OK: i32 = 1;
const TYPE_OK_CANCEL: i32 = 2;
const DLG_TIMEOUT: i32 = 10;
const DLG_OK: i32 = 11;
const DLG_CANCEL: i32 = 12;
const OK_BUTTON: i32 = 20;
const CANCEL_BUTTON: i32 = 21;
const TIMEOUT_INFINITE: i32 = -1;
// "기본적으로 화면에 출력되는 시간은 3초" — the documented display time of a
// dialog without buttons.
const DEFAULT_TIMEOUT_MILLIS: i32 = 3000;

// class org.kwis.msp.lwc.DialogComponent
#[java_class(name = "org/kwis/msp/lwc/DialogComponent", extends = "org/kwis/msp/lwc/ShellComponent", public)]
pub struct DialogComponent {
    #[field(public, static)]
    TYPE_NONE: i32,
    #[field(public, static)]
    TYPE_OK: i32,
    #[field(public, static)]
    TYPE_OK_CANCEL: i32,
    #[field(public, static)]
    DLG_TIMEOUT: i32,
    #[field(public, static)]
    DLG_OK: i32,
    #[field(public, static)]
    DLG_CANCEL: i32,
    #[field(public, static)]
    OK_BUTTON: i32,
    #[field(public, static)]
    CANCEL_BUTTON: i32,
    #[field(public, static)]
    TIMEOUT_INFINITE: i32,
    #[field(protected)]
    actionState: i32,
    #[field(private)]
    dialogType: i32,
    #[field(private)]
    timeout: i32,
    #[field(private)]
    title: ClassInstanceRef<String>,
    #[field(private)]
    dataComponent: ClassInstanceRef<Component>,
    #[field(private)]
    okString: ClassInstanceRef<String>,
    #[field(private)]
    cancelString: ClassInstanceRef<String>,
}

#[java_methods]
impl DialogComponent {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::<clinit>");

        let class = "org/kwis/msp/lwc/DialogComponent";
        jvm.put_static_field(class, "TYPE_NONE", "I", TYPE_NONE).await?;
        jvm.put_static_field(class, "TYPE_OK", "I", TYPE_OK).await?;
        jvm.put_static_field(class, "TYPE_OK_CANCEL", "I", TYPE_OK_CANCEL).await?;
        jvm.put_static_field(class, "DLG_TIMEOUT", "I", DLG_TIMEOUT).await?;
        jvm.put_static_field(class, "DLG_OK", "I", DLG_OK).await?;
        jvm.put_static_field(class, "DLG_CANCEL", "I", DLG_CANCEL).await?;
        jvm.put_static_field(class, "OK_BUTTON", "I", OK_BUTTON).await?;
        jvm.put_static_field(class, "CANCEL_BUTTON", "I", CANCEL_BUTTON).await?;
        jvm.put_static_field(class, "TIMEOUT_INFINITE", "I", TIMEOUT_INFINITE).await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, r#type: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::<init>({this:?}, {type})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "()V", ()).await?;
        Self::store(jvm, &mut this, None.into(), None.into(), r#type).await
    }

    #[method(constructor, public)]
    async fn init_with_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
        title: ClassInstanceRef<String>,
        r#type: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::<init>({this:?}, {component:?}, {title:?}, {type})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "()V", ()).await?;
        Self::store(jvm, &mut this, component, title, r#type).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(constructor, public)]
    async fn init_with_bounds(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
        title: ClassInstanceRef<String>,
        r#type: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::<init>({this:?}, {component:?}, {title:?}, {type}, {x}, {y}, {width}, {height})");

        let _: () = jvm
            .invoke_special(&this, "org/kwis/msp/lwc/ShellComponent", "<init>", "(IIII)V", (x, y, width, height))
            .await?;
        Self::store(jvm, &mut this, component, title, r#type).await
    }

    async fn store(
        jvm: &Jvm,
        this: &mut ClassInstanceRef<Self>,
        component: ClassInstanceRef<Component>,
        title: ClassInstanceRef<String>,
        r#type: i32,
    ) -> JvmResult<()> {
        jvm.put_field(
            this,
            "org/kwis/msp/lwc/DialogComponent",
            "dataComponent",
            "Lorg/kwis/msp/lwc/Component;",
            component,
        )
        .await?;
        jvm.put_field(this, "org/kwis/msp/lwc/DialogComponent", "title", "Ljava/lang/String;", title)
            .await?;
        Self::apply_type(jvm, this, r#type).await
    }

    // A dialog without buttons closes by itself after the documented three
    // seconds; one with buttons waits for them.
    async fn apply_type(jvm: &Jvm, this: &mut ClassInstanceRef<Self>, r#type: i32) -> JvmResult<()> {
        let timeout = if r#type == TYPE_NONE { DEFAULT_TIMEOUT_MILLIS } else { TIMEOUT_INFINITE };
        jvm.put_field(this, "org/kwis/msp/lwc/DialogComponent", "dialogType", "I", r#type).await?;
        jvm.put_field(this, "org/kwis/msp/lwc/DialogComponent", "timeout", "I", timeout).await?;

        Ok(())
    }

    async fn title(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<RustString> {
        let title: ClassInstanceRef<String> = jvm
            .get_field(this, "org/kwis/msp/lwc/DialogComponent", "title", "Ljava/lang/String;")
            .await?;
        if title.is_null() {
            return Ok(RustString::new());
        }

        JavaLangString::to_rust_string(jvm, &title).await
    }

    // TODO: the modal answer. See the comment at the call site in do_modal.
    #[method(public)]
    async fn do_modal(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        let r#type: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/DialogComponent", "dialogType", "I").await?;
        let title = Self::title(jvm, &this).await?;
        let action = match r#type {
            TYPE_NONE => DLG_TIMEOUT,
            _ => DLG_OK,
        };
        tracing::warn!("stub org.kwis.msp.lwc.DialogComponent::doModal({this:?}) type {type} title {title:?} -> {action}");

        jvm.put_field(&mut this, "org/kwis/msp/lwc/DialogComponent", "actionState", "I", action)
            .await?;

        Ok(action)
    }

    #[method(public)]
    async fn show(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        let title = Self::title(jvm, &this).await?;
        tracing::warn!("stub org.kwis.msp.lwc.DialogComponent::show({this:?}) title {title:?}");

        Ok(())
    }

    #[method(public)]
    async fn get_action_state(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::getActionState({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lwc/DialogComponent", "actionState", "I").await
    }

    #[method(public)]
    async fn get_timeout(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::getTimeout({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lwc/DialogComponent", "timeout", "I").await
    }

    #[method(public)]
    async fn set_timeout(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, timeout: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::setTimeout({this:?}, {timeout})");

        jvm.put_field(&mut this, "org/kwis/msp/lwc/DialogComponent", "timeout", "I", timeout)
            .await
    }

    #[method(public)]
    async fn set_type(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, r#type: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::setType({this:?}, {type})");

        Self::apply_type(jvm, &mut this, r#type).await
    }

    #[method(public)]
    async fn set_button_string(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        button_type: i32,
        label: ClassInstanceRef<String>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.DialogComponent::setButtonString({this:?}, {button_type}, {label:?})");

        match button_type {
            OK_BUTTON => {
                jvm.put_field(&mut this, "org/kwis/msp/lwc/DialogComponent", "okString", "Ljava/lang/String;", label)
                    .await
            }
            CANCEL_BUTTON => {
                jvm.put_field(&mut this, "org/kwis/msp/lwc/DialogComponent", "cancelString", "Ljava/lang/String;", label)
                    .await
            }
            _ => {
                tracing::warn!("org.kwis.msp.lwc.DialogComponent::setButtonString: unknown button type {button_type}");
                Ok(())
            }
        }
    }

    // Child layout; LWC geometry is not modeled yet (see ContainerComponent::validate).
    #[method(public)]
    async fn layout(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("stub org.kwis.msp.lwc.DialogComponent::layout({this:?})");

        Ok(())
    }

    #[method(protected)]
    async fn paint_frame(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("stub org.kwis.msp.lwc.DialogComponent::paintFrame({this:?}, {graphics:?})");

        Ok(())
    }
}
