use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// interface javax.microedition.io.ContentConnection
#[java_class(
    name = "javax/microedition/io/ContentConnection",
    implements("javax/microedition/io/StreamConnection"),
    public,
    interface,
    abstract
)]
pub struct ContentConnection;

#[java_methods]
impl ContentConnection {
    #[method(public)]
    async fn get_type(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_encoding(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_length(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i64>;
}
