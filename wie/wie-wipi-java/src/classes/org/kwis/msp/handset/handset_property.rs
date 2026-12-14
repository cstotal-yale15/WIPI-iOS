use jvm::{ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// class org.kwis.msp.handset.HandsetProperty
#[java_class(name = "org/kwis/msp/handset/HandsetProperty", public)]
pub struct HandsetProperty;

#[java_methods]
impl HandsetProperty {
    #[method(public, static)]
    async fn get_system_property(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<ClassInstanceRef<String>> {
        let name = JavaLangString::to_rust_string(jvm, &name).await?;
        tracing::debug!("org.kwis.msp.handset.HandsetProperty::getSystemProperty({name})");

        // The values a Korean handset answers (wfeature's table). VOLUMELEVEL and VIBRATORLEVEL are the
        // number of steps the hardware has, not a setting: titles divide by them or parse them in
        // startApp (요구르팅, 2006월드올림픽, 드래곤나이트2, 메이플스토리 궁수편, 알바_전설_편의점2 died
        // on Integer.parseInt("")). PHONENUMBER is the four digits MC_knlGetSystemProperty answers
        // (see the note there: four digits or fewer is a handset with no line, and a title divides by
        // or slices the number). MIN stays empty. PHONEMODEL answers a real handset (LG-KH1300, a
        // 240x320 KTF phone, as the reference emulator also reports): titles match it against a
        // built-in device table, and "Emulator" matched no entry, so 삼국쟁패2 took the path that
        // read a carried-over save and quit. A real model takes the path the game was tested on.
        let value = match name.as_ref() {
            "VOLUMELEVEL" => "5",
            "VIBRATORLEVEL" => "0",
            "RSSILEVEL" => "30",
            "MAXRSSILEVEL" => "100",
            "BATTERYLEVEL" => "100",
            "MAXBATTLEVEL" => "100",
            "TIMEZONE" => "GMT+09:00",
            "ESN" => "00000000",
            "PHONENUMBER" => "0100",
            "ANNUN_CALL" | "ANNUN_SMS" | "ANNUN_SILENT" | "ANNUN_ALARM" | "ANNUN_SECURITY" => "0",
            "CURRENTCH" | "AIRPLANE_MODE" | "ROAMING_AREA" | "DS_LOCK" => "0",
            "PHONEMODEL" => "LG-KH1300",
            _ => "",
        };

        let result = JavaLangString::from_rust_string(jvm, value).await?;
        Ok(result.into())
    }

    #[method(public, static)]
    async fn set_system_property(_: &Jvm, _: &mut WieJvmContext, id: ClassInstanceRef<String>, value: ClassInstanceRef<String>) -> JvmResult<bool> {
        tracing::warn!("stub org.kwis.msp.handset.HandsetProperty::setSystemProperty({id:?}, {value:?})");

        Ok(false)
    }
}
