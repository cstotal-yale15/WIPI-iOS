use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.ktf.kfc.GProgressBar: a progress bar component (테일즈판타지 links it). Nothing
// documents its members; they are added as titles are seen to call them. 테일즈판타지 sets the
// range and the value of one it never shows, so the bar keeps them and draws nothing.
#[java_class(name = "com/ktf/kfc/GProgressBar", extends = "org/kwis/msp/lwc/Component", public)]
pub struct GProgressBar {
    #[field(private)]
    maximum: i32,
    #[field(private)]
    value: i32,
}

#[java_methods]
impl GProgressBar {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GProgressBar::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(public)]
    async fn set_maximum(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, maximum: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GProgressBar::setMaximum({this:?}, {maximum})");

        jvm.put_field(&mut this, "com/ktf/kfc/GProgressBar", "maximum", "I", maximum).await?;

        Ok(true)
    }

    #[method(public)]
    async fn set_value(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, value: i32) -> JvmResult<bool> {
        tracing::debug!("com.ktf.kfc.GProgressBar::setValue({this:?}, {value})");

        jvm.put_field(&mut this, "com/ktf/kfc/GProgressBar", "value", "I", value).await?;

        Ok(true)
    }
}
