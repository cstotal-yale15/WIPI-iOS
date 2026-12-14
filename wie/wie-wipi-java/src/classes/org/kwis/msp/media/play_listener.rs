use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::media::Clip;

// interface org.kwis.msp.media.PlayListener: `playUpdate(Clip clip, int event, int parm)` tells a
// title what its clip did. Events: ERROR -1, END_OF_DATA 1, START 2, STOP 3, PAUSE 4, RESUME 5,
// RECORD 6, FULL_OF_DATA 7.
#[java_class(name = "org/kwis/msp/media/PlayListener", public, interface, abstract)]
pub struct PlayListener;

#[java_methods]
impl PlayListener {
    pub const END_OF_DATA: i32 = 1;

    #[method(public)]
    async fn play_update(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        clip: ClassInstanceRef<Clip>,
        event: i32,
        parm: i32,
    ) -> JvmResult<()>;
}
