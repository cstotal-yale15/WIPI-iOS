use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;

// interface javax.microedition.io.HttpConnection
#[java_class(
    name = "javax/microedition/io/HttpConnection",
    implements("javax/microedition/io/ContentConnection"),
    public,
    interface,
    abstract
)]
pub struct HttpConnection;

#[java_methods]
impl HttpConnection {
    #[method(name = "getURL", public)]
    async fn get_url(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_protocol(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_host(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_file(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_ref(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_query(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_port(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i32>;

    #[method(public)]
    async fn get_request_method(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn set_request_method(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, method: ClassInstanceRef<String>) -> Result<()>;

    #[method(public)]
    async fn get_request_property(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        key: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn set_request_property(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        key: ClassInstanceRef<String>,
        value: ClassInstanceRef<String>,
    ) -> Result<()>;

    #[method(public)]
    async fn get_response_code(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i32>;

    #[method(public)]
    async fn get_response_message(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_expiration(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i64>;

    #[method(public)]
    async fn get_date(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i64>;

    #[method(public)]
    async fn get_last_modified(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i64>;

    #[method(public)]
    async fn get_header_field(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        name: ClassInstanceRef<String>,
    ) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_header_field_int(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        name: ClassInstanceRef<String>,
        default: i32,
    ) -> Result<i32>;

    #[method(public)]
    async fn get_header_field_date(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        name: ClassInstanceRef<String>,
        default: i64,
    ) -> Result<i64>;

    #[method(name = "getHeaderField", public)]
    async fn get_header_field_by_index(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
    ) -> Result<ClassInstanceRef<String>>;

    #[method(public)]
    async fn get_header_field_key(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> Result<ClassInstanceRef<String>>;
}
