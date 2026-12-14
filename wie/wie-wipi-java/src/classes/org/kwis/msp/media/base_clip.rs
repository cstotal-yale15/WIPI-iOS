use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::media::Player;

// not in reference, but called by some apps..
// class org.kwis.msp.media.BaseClip
#[java_class(name = "org/kwis/msp/media/BaseClip", public, abstract)]
pub struct BaseClip {
    #[field(private)]
    player: ClassInstanceRef<Player>,
}

#[java_methods]
impl BaseClip {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.media.BaseClip::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        Ok(())
    }

    #[method(public)]
    async fn put_data(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        buffer: ClassInstanceRef<Array<i8>>,
        offset: i32,
        length: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.media.Clip::putData({this:?}, {buffer:?}, {offset}, {length})");

        let input_stream = jvm.new_class("java/io/ByteArrayInputStream", "([BII)V", (buffer, offset, length)).await?;
        let r#type = JavaLangString::from_rust_string(jvm, "application/vnd.smaf").await?;

        let mut player: ClassInstanceRef<Player> = jvm
            .invoke_static(
                "javax/microedition/media/Manager",
                "createPlayer",
                "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/microedition/media/Player;",
                (input_stream, r#type),
            )
            .await?;

        // Data appended to a loaded clip replaces its player; the PlayListener a title set on the
        // clip in between (kept on the player, see Clip::setListener) moves to the new one.
        let previous: ClassInstanceRef<Player> = jvm
            .get_field(&this, "org/kwis/msp/media/BaseClip", "player", "Ljavax/microedition/media/Player;")
            .await?;
        if !previous.is_null()
            && !player.is_null()
            && jvm.is_instance(&**previous, "net/wie/SmafPlayer")
            && jvm.is_instance(&**player, "net/wie/SmafPlayer")
        {
            let listener: ClassInstanceRef<Object> = jvm
                .get_field(&previous, "net/wie/SmafPlayer", "wipiListener", "Ljava/lang/Object;")
                .await?;
            let generation: i32 = jvm.get_field(&previous, "net/wie/SmafPlayer", "playGeneration", "I").await?;
            jvm.put_field(&mut player, "net/wie/SmafPlayer", "wipiListener", "Ljava/lang/Object;", listener)
                .await?;
            jvm.put_field(&mut player, "net/wie/SmafPlayer", "playGeneration", "I", generation)
                .await?;
        }

        jvm.put_field(
            &mut this,
            "org/kwis/msp/media/BaseClip",
            "player",
            "Ljavax/microedition/media/Player;",
            player,
        )
        .await?;

        Ok(length)
    }

    #[method(public)]
    async fn set_buffer(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        buffer: ClassInstanceRef<Array<i8>>,
        size: i32,
    ) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.BaseClip::setBuffer({this:?}, {buffer:?}, {size})");

        let written: i32 = jvm
            .invoke_virtual(&this, "org/kwis/msp/media/BaseClip", "putData", "([BII)I", (buffer, 0, size))
            .await?;

        Ok(written == size)
    }

    #[method(public)]
    async fn clear_data(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.media.BaseClip::clearData({this:?})");

        let player: ClassInstanceRef<Player> = jvm
            .get_field(&this, "org/kwis/msp/media/BaseClip", "player", "Ljavax/microedition/media/Player;")
            .await?;
        if player.is_null() {
            return Ok(());
        }

        let _: () = jvm.invoke_virtual(&player, "javax/microedition/media/Player", "close", "()V", ()).await?;

        jvm.put_field(
            &mut this,
            "org/kwis/msp/media/BaseClip",
            "player",
            "Ljavax/microedition/media/Player;",
            None,
        )
        .await?;

        Ok(())
    }

    #[method(public)]
    async fn available_data_size(_jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub org.kwis.msp.media.BaseClip::availableDataSize({this:?})");

        Ok(10000000 as _)
    }
}
