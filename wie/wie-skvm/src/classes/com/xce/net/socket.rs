use jvm::{Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.xce.net.Socket
//
// The vendor's socket. The titles only touch its PPP session controls — how long the dial-up link is
// kept after the last socket closes, and closing it — before and after their network menus; there is
// no link here to keep or close.
#[java_class(name = "com/xce/net/Socket", public)]
pub struct Socket;

#[java_methods]
impl Socket {
    #[method(name = "setPPPPreserveTime", public, static)]
    async fn set_ppp_preserve_time(_jvm: &Jvm, _context: &mut WieJvmContext, seconds: i32) -> JvmResult<()> {
        tracing::debug!("com.xce.net.Socket::setPPPPreserveTime({seconds})");

        Ok(())
    }

    #[method(name = "PPPClose", public, static)]
    async fn ppp_close(_jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.xce.net.Socket::PPPClose()");

        Ok(())
    }
}
