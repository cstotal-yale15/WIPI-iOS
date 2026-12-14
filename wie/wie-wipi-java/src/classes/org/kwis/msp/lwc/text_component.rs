use alloc::string::String as RustString;

use jvm::{Array, ClassInstanceRef, JavaChar, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lcdui::InputMethodHandler;

// class org.kwis.msp.lwc.TextComponent
#[java_class(name = "org/kwis/msp/lwc/TextComponent", extends = "org/kwis/msp/lwc/Component", public, abstract)]
pub struct TextComponent {
    #[field(protected)]
    m_cPos: i32,
    #[field(protected)]
    iMode: i32,
    #[field(protected)]
    maxLength: i32,
    #[field(protected)]
    m_td: Array<JavaChar>,
    #[field(protected)]
    imHandler: ClassInstanceRef<InputMethodHandler>,
}

#[java_methods]
impl TextComponent {
    #[method(constructor, protected)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<TextComponent>) -> JvmResult<()> {
        tracing::debug!("stub org.kwis.msp.lwc.TextComponent::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;

        // TODO constant. 0: CONSTRAINT_ANY
        let im_handler = jvm.new_class("org/kwis/msp/lcdui/InputMethodHandler", "(I)V", (0,)).await?;

        jvm.put_field(
            &mut this,
            "org/kwis/msp/lwc/TextComponent",
            "imHandler",
            "Lorg/kwis/msp/lcdui/InputMethodHandler;",
            im_handler,
        )
        .await?;

        Ok(())
    }

    #[method(public)]
    async fn set_string(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<TextComponent>,
        data: ClassInstanceRef<String>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.TextComponent::setString({this:?}, {data:?})");

        let chars = if data.is_null() {
            alloc::vec::Vec::new()
        } else {
            JavaLangString::to_rust_string(jvm, &data)
                .await?
                .encode_utf16()
                .collect::<alloc::vec::Vec<JavaChar>>()
        };
        let mut array: ClassInstanceRef<Array<JavaChar>> = jvm.instantiate_array("C", chars.len()).await?.into();
        jvm.store_array(&mut array, 0, chars).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/TextComponent", "m_td", "[C", array).await?;

        Ok(())
    }

    #[method(public)]
    async fn set_max_length(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<TextComponent>, max_length: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.TextComponent::setMaxLength({this:?}, {max_length})");

        jvm.put_field(&mut this, "org/kwis/msp/lwc/TextComponent", "maxLength", "I", max_length)
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn get_string(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<TextComponent>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("org.kwis.msp.lwc.TextComponent::getString({this:?})");

        let array: ClassInstanceRef<Array<JavaChar>> = jvm.get_field(&this, "org/kwis/msp/lwc/TextComponent", "m_td", "[C").await?;
        let text = if array.is_null() {
            RustString::new()
        } else {
            let length = jvm.array_length(&array).await?;
            RustString::from_utf16_lossy(&jvm.load_array(&array, 0, length).await?)
        };

        Ok(JavaLangString::from_rust_string(jvm, &text).await?.into())
    }
}
