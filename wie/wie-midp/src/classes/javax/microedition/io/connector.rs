use alloc::string::String as RustString;

use jvm::{ClassInstanceRef, JavaError, Jvm, Result, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    io::{DataInputStream, DataOutputStream, InputStream, OutputStream},
    lang::String,
};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::io::Connection;

// class javax.microedition.io.Connector
//
// The host gives applications no network: every open fails the way a handset without coverage
// does, with ConnectionNotFoundException (an IOException), which titles handle as "network error".
#[java_class(name = "javax/microedition/io/Connector", public)]
pub struct Connector;

#[java_methods]
impl Connector {
    #[method(public, static)]
    async fn open(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<Connection>> {
        tracing::warn!("stub javax.microedition.io.Connector::open({name:?})");

        Err(Self::unavailable(jvm, &name).await)
    }

    #[method(name = "open", public, static)]
    async fn open_with_mode(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>, mode: i32) -> Result<ClassInstanceRef<Connection>> {
        tracing::warn!("stub javax.microedition.io.Connector::open({name:?}, {mode})");

        Err(Self::unavailable(jvm, &name).await)
    }

    #[method(name = "open", public, static)]
    async fn open_with_mode_and_timeouts(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        name: ClassInstanceRef<String>,
        mode: i32,
        timeouts: bool,
    ) -> Result<ClassInstanceRef<Connection>> {
        tracing::warn!("stub javax.microedition.io.Connector::open({name:?}, {mode}, {timeouts})");

        Err(Self::unavailable(jvm, &name).await)
    }

    #[method(public, static)]
    async fn open_input_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<InputStream>> {
        tracing::warn!("stub javax.microedition.io.Connector::openInputStream({name:?})");

        Err(Self::unavailable(jvm, &name).await)
    }

    #[method(public, static)]
    async fn open_data_input_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<DataInputStream>> {
        tracing::warn!("stub javax.microedition.io.Connector::openDataInputStream({name:?})");

        Err(Self::unavailable(jvm, &name).await)
    }

    #[method(public, static)]
    async fn open_output_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<OutputStream>> {
        tracing::warn!("stub javax.microedition.io.Connector::openOutputStream({name:?})");

        Err(Self::unavailable(jvm, &name).await)
    }

    #[method(public, static)]
    async fn open_data_output_stream(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<DataOutputStream>> {
        tracing::warn!("stub javax.microedition.io.Connector::openDataOutputStream({name:?})");

        Err(Self::unavailable(jvm, &name).await)
    }

    // The exception carries the refused URL so that a title's error report names the connection.
    async fn unavailable(jvm: &Jvm, name: &ClassInstanceRef<String>) -> JavaError {
        let name = if name.is_null() {
            RustString::new()
        } else {
            match JavaLangString::to_rust_string(jvm, name).await {
                Ok(name) => name,
                Err(error) => return error,
            }
        };

        jvm.exception("javax/microedition/io/ConnectionNotFoundException", &name).await
    }
}
