use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.xce.lcdui.XEventHandler
//
// The vendor's event dispatcher. Titles reach the one instance through the static `eventHandler` and
// call `restoreDisplay` after the platform input method has drawn over the screen, to get their own
// frame back; nothing here draws over a title, so the restore is a redraw request.
#[java_class(name = "com/xce/lcdui/XEventHandler", public)]
pub struct XEventHandler {
    #[field(public, static)]
    eventHandler: ClassInstanceRef<Self>,
}

#[java_methods]
impl XEventHandler {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.xce.lcdui.XEventHandler::<clinit>");

        let handler = jvm.new_class("com/xce/lcdui/XEventHandler", "()V", ()).await?;
        jvm.put_static_field("com/xce/lcdui/XEventHandler", "eventHandler", "Lcom/xce/lcdui/XEventHandler;", handler)
            .await
    }

    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.xce.lcdui.XEventHandler::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn restore_display(_jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.xce.lcdui.XEventHandler::restoreDisplay({this:?})");

        context.system().platform().screen().request_redraw().unwrap();

        Ok(())
    }
}
