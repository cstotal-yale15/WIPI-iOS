use jvm::{Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.xce.jam.XBrowser
//
// The handset's application manager. Titles tell it which network mode their session wants before
// going online; nothing here goes online.
#[java_class(name = "com/xce/jam/XBrowser", public)]
pub struct XBrowser;

#[java_methods]
impl XBrowser {
    #[method(public, static)]
    async fn set_network_mode(_jvm: &Jvm, _context: &mut WieJvmContext, mode: i32) -> JvmResult<()> {
        tracing::debug!("com.xce.jam.XBrowser::setNetworkMode({mode})");

        Ok(())
    }
}
