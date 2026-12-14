use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class wec.SYSTheme: LG's theme store, where a title offers a sound as a ringtone. The handset's
// store is not here, so saving an item is refused. 월드장기체스 links the class at load.
#[java_class(name = "wec/SYSTheme", public)]
pub struct SYSTheme {
    // Native imports link this field eagerly.
    #[field(public, static, final)]
    FORMAT_SOUND_MA3: i32,
    #[field(public, static, final)]
    ITEM_GROUP_SOUND_DEFAULT: i32,
}

#[java_methods]
impl SYSTheme {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("wec.SYSTheme::<clinit>");

        // The values are not documented; a title only hands them back to saveItem.
        jvm.put_static_field("wec/SYSTheme", "FORMAT_SOUND_MA3", "I", 1).await?;
        jvm.put_static_field("wec/SYSTheme", "ITEM_GROUP_SOUND_DEFAULT", "I", 0).await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn init(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("wec.SYSTheme::<init>({this:?})");

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public)]
    async fn save_item(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        format: i32,
        group: i32,
        name: ClassInstanceRef<String>,
        data: ClassInstanceRef<Array<i8>>,
        length: i32,
    ) -> JvmResult<i32> {
        tracing::warn!("stub wec.SYSTheme::saveItem({this:?}, {format}, {group}, {name:?}, {data:?}, {length})");

        Ok(-1)
    }
}
