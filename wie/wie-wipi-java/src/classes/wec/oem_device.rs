use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;

// class wec.OEMDevice
#[java_class(name = "wec/OEMDevice", public, final)]
pub struct OEMDevice;

#[java_methods]
impl OEMDevice {
    #[method(descriptor = "()Lwec/AddressBook;", public, static)]
    async fn get_address_book(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Object>> {
        tracing::warn!("stub wec.OEMDevice::getAddressBook()");

        // address book is not supported on the host; the API allows null
        Ok(None.into())
    }

    #[method(name = "getDMInfo", descriptor = "()Lwec/DMInfo;", public, static)]
    async fn get_dm_info(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Object>> {
        tracing::debug!("wec.OEMDevice::getDMInfo()");

        let info = jvm.new_class("wec/DMInfo", "()V", ()).await?;

        Ok(info.into())
    }

    #[method(name = "getSYSTheme", descriptor = "()Lwec/SYSTheme;", public, static)]
    async fn get_sys_theme(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Object>> {
        tracing::debug!("wec.OEMDevice::getSYSTheme()");

        // The store refuses every item (see SYSTheme), but a title that asks gets an object to ask.
        let theme = jvm.new_class("wec/SYSTheme", "()V", ()).await?;

        Ok(theme.into())
    }
}
