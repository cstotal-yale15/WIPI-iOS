use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::util::Vector;

use wie_backend::Event;
use wie_jvm_support::{JvmSupport, WieJvmContext};

use crate::classes::org::kwis::msp::media::{BaseClip, Clip, PlayListener};

// class org.kwis.msp.media.Player
#[java_class(name = "org/kwis/msp/media/Player", public)]
pub struct Player {
    // Clips whose end-of-data is still to be delivered: the event that delivers it holds
    // the clip past any Java reference, so a static root keeps the collector off it.
    #[field(private, static)]
    pendingClips: ClassInstanceRef<Vector>,
}

#[java_methods]
impl Player {
    #[method(public, static)]
    async fn pause(_: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>) -> JvmResult<bool> {
        tracing::warn!("stub org.kwis.msp.media.Player::pause({clip:?})");

        Ok(false)
    }

    #[method(public, static)]
    async fn stop(_: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>) -> JvmResult<bool> {
        tracing::warn!("stub org.kwis.msp.media.Player::stop({clip:?})");

        Ok(false)
    }

    #[method(public, static)]
    async fn resume(_: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>) -> JvmResult<bool> {
        tracing::warn!("stub org.kwis.msp.media.Player::resume({clip:?})");

        Ok(false)
    }

    #[method(public, static)]
    async fn play(_: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>, repeat: bool) -> JvmResult<bool> {
        tracing::warn!("stub org.kwis.msp.media.Player::play({clip:?}, {repeat})");

        Ok(false)
    }

    #[method(public, static)]
    async fn record(_: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<BaseClip>) -> JvmResult<bool> {
        tracing::warn!("stub org.kwis.msp.media.Player::record({clip:?})");

        Ok(false)
    }

    #[method(name = "play", public, static)]
    async fn play_clip(jvm: &Jvm, context: &mut WieJvmContext, clip: ClassInstanceRef<Clip>, repeat: bool) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::play({clip:?}, {repeat})");

        if clip.is_null() {
            return Ok(false);
        }
        let player = Clip::player(jvm, &clip).await?;

        if !player.is_null() {
            let _: () = jvm.invoke_virtual(&player, "net/wie/SmafPlayer", "start", "(Z)V", (repeat,)).await?;

            // A clip played once ends when its sequence does; the sink does not report it, so the
            // end is scheduled from the duration (microseconds, -1 when unknown) on the system event
            // queue, like an Alert's timeout. Only the end is delivered, and not from inside play or
            // stop (a title's handler commonly stops or replays the clip) nor from a Java thread of
            // its own (a second thread races a title's own loading thread: 트랜스포머's second launch
            // threw in its loader once a timer thread ran beside it).
            let generation = Clip::next_generation(jvm, &clip).await?;
            if !repeat {
                let duration: i64 = jvm
                    .invoke_virtual(&player, "javax/microedition/media/Player", "getDuration", "()J", ())
                    .await?;
                if duration > 0 {
                    let pending = Self::pending_clips(jvm).await?;
                    let _: () = jvm
                        .invoke_virtual(&pending, "java/util/Vector", "addElement", "(Ljava/lang/Object;)V", (clip.clone(),))
                        .await?;

                    let due = context.system().platform().now() + (duration / 1000) as u64;
                    let timer_jvm = jvm.clone();
                    context.system().event_queue().push(Event::timer(due, move || {
                        let jvm = timer_jvm;
                        async move {
                            let result: JvmResult<()> = async {
                                let pending = Self::pending_clips(&jvm).await?;
                                let _: bool = jvm
                                    .invoke_virtual(&pending, "java/util/Vector", "removeElement", "(Ljava/lang/Object;)Z", (clip.clone(),))
                                    .await?;
                                if Clip::generation(&jvm, &clip).await? != generation {
                                    return Ok(());
                                }
                                Clip::notify(&jvm, &clip, PlayListener::END_OF_DATA).await
                            }
                            .await;

                            match result {
                                Ok(()) => Ok(()),
                                Err(error) => Err(JvmSupport::to_wie_err(&jvm, error).await),
                            }
                        }
                    }));
                }
            }

            Ok(true)
        } else {
            Ok(false)
        }
    }

    async fn pending_clips(jvm: &Jvm) -> JvmResult<ClassInstanceRef<Vector>> {
        let pending: ClassInstanceRef<Vector> = jvm
            .get_static_field("org/kwis/msp/media/Player", "pendingClips", "Ljava/util/Vector;")
            .await?;
        if !pending.is_null() {
            return Ok(pending);
        }
        let pending: ClassInstanceRef<Vector> = jvm.new_class("java/util/Vector", "()V", ()).await?.into();
        jvm.put_static_field("org/kwis/msp/media/Player", "pendingClips", "Ljava/util/Vector;", pending.clone())
            .await?;

        Ok(pending)
    }

    #[method(name = "stop", public, static)]
    async fn stop_clip(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<Clip>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::stop({clip:?})");

        if clip.is_null() {
            return Ok(false);
        }
        let player = Clip::player(jvm, &clip).await?;

        if !player.is_null() {
            let _: () = jvm.invoke_virtual(&player, "javax/microedition/media/Player", "stop", "()V", ()).await?;

            Clip::next_generation(jvm, &clip).await?;

            return Ok(true);
        }

        Ok(false)
    }

    #[method(name = "resume", public, static)]
    async fn resume_clip(jvm: &Jvm, _: &mut WieJvmContext, clip: ClassInstanceRef<Clip>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.media.Player::resume({clip:?})");

        if clip.is_null() {
            return Ok(false);
        }
        let player = Clip::player(jvm, &clip).await?;

        if !player.is_null() {
            // start(Z) is SmafPlayer's own entry point (see play_clip); the MIDP Player
            // interface only declares start()V, so looking it up there fails.
            let _: () = jvm.invoke_virtual(&player, "net/wie/SmafPlayer", "start", "(Z)V", (false,)).await?;

            return Ok(true);
        }

        Ok(false)
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::run_jvm_test;
    use wie_util::Result;

    use crate::{classes::org::kwis::msp::media::Clip, get_protos};

    #[test]
    fn test_clip_playback_uses_repeat_overload() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let r#type: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "audio/test").await?.into();
            let data = jvm.instantiate_array("B", 0).await?;
            let clip: ClassInstanceRef<Clip> = jvm
                .new_class("org/kwis/msp/media/Clip", "(Ljava/lang/String;[B)V", (r#type, data))
                .await?
                .into();

            let played: bool = jvm
                .invoke_static("org/kwis/msp/media/Player", "play", "(Lorg/kwis/msp/media/Clip;Z)Z", (clip.clone(), true))
                .await?;
            let stopped: bool = jvm
                .invoke_static("org/kwis/msp/media/Player", "stop", "(Lorg/kwis/msp/media/Clip;)Z", (clip,))
                .await?;

            assert!(played);
            assert!(stopped);

            Ok(())
        })
    }
}
