use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class m.V3
// Titles read and write the coordinates directly.
#[java_class(name = "m/V3", public)]
pub struct V3 {
    #[field(public)]
    x: i32,
    #[field(public)]
    y: i32,
    #[field(public)]
    z: i32,
}

#[java_methods]
impl V3 {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("m.V3::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(constructor, public)]
    async fn init_with_coordinates(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, z: i32) -> JvmResult<()> {
        tracing::debug!("m.V3::<init>({this:?}, {x}, {y}, {z})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        Self::write(jvm, &this, [x, y, z]).await
    }

    #[method(public)]
    async fn set(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, z: i32) -> JvmResult<()> {
        tracing::debug!("m.V3::set({this:?}, {x}, {y}, {z})");

        Self::write(jvm, &this, [x, y, z]).await
    }

    pub async fn read(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<[i32; 3]> {
        if this.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "vector is null").await);
        }
        Ok([
            jvm.get_field(this, "m/V3", "x", "I").await?,
            jvm.get_field(this, "m/V3", "y", "I").await?,
            jvm.get_field(this, "m/V3", "z", "I").await?,
        ])
    }

    pub async fn write(jvm: &Jvm, this: &ClassInstanceRef<Self>, [x, y, z]: [i32; 3]) -> JvmResult<()> {
        if this.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "vector is null").await);
        }
        let mut this = this.clone();
        jvm.put_field(&mut this, "m/V3", "x", "I", x).await?;
        jvm.put_field(&mut this, "m/V3", "y", "I", y).await?;
        jvm.put_field(&mut this, "m/V3", "z", "I", z).await
    }
}
