use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.sun.midp.lcdui.InputMethodHandler
//
// The reference implementation's input-method switch, which the SK-VM left reachable: a title reads
// the current mode to draw its indicator and sets the one it wants. The mode is a number the title
// chooses and reads back; nothing else interprets it.
#[java_class(name = "com/sun/midp/lcdui/InputMethodHandler", public)]
pub struct InputMethodHandler {
    #[field(private, static)]
    handler: ClassInstanceRef<Self>,
    #[field(private)]
    mode: i32,
}

#[java_methods]
impl InputMethodHandler {
    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.sun.midp.lcdui.InputMethodHandler::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&mut this, "com/sun/midp/lcdui/InputMethodHandler", "mode", "I", 1).await
    }

    #[method(public, static)]
    async fn get_input_method_handler(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("com.sun.midp.lcdui.InputMethodHandler::getInputMethodHandler()");

        let handler: ClassInstanceRef<Self> = jvm
            .get_static_field(
                "com/sun/midp/lcdui/InputMethodHandler",
                "handler",
                "Lcom/sun/midp/lcdui/InputMethodHandler;",
            )
            .await?;
        if !handler.is_null() {
            return Ok(handler);
        }

        let handler: ClassInstanceRef<Self> = jvm.new_class("com/sun/midp/lcdui/InputMethodHandler", "()V", ()).await?.into();
        jvm.put_static_field(
            "com/sun/midp/lcdui/InputMethodHandler",
            "handler",
            "Lcom/sun/midp/lcdui/InputMethodHandler;",
            handler.clone(),
        )
        .await?;

        Ok(handler)
    }

    #[method(public)]
    async fn get_input_mode(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.sun.midp.lcdui.InputMethodHandler::getInputMode({this:?})");

        jvm.get_field(&this, "com/sun/midp/lcdui/InputMethodHandler", "mode", "I").await
    }

    #[method(public)]
    async fn switch_input_mode(jvm: &Jvm, _context: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, mode: i32) -> JvmResult<()> {
        tracing::debug!("com.sun.midp.lcdui.InputMethodHandler::switchInputMode({this:?}, {mode})");

        jvm.put_field(&mut this, "com/sun/midp/lcdui/InputMethodHandler", "mode", "I", mode).await
    }
}
