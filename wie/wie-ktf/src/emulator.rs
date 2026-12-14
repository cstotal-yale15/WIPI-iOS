use core::{mem::size_of, pin::Pin, task::Poll};

use alloc::{borrow::ToOwned, boxed::Box, collections::BTreeMap, format, string::String, vec, vec::Vec};

use bytemuck::Zeroable;
use futures::future::poll_fn;
use jvm::{ClassInstance, ClassInstanceRef, Result as JvmResult, runtime::JavaLangString};
use rustjava_runtime::classes::java::lang::Class;

use wie_backend::{DEFAULT_PHONE_NUMBER, Emulator, Event, GuestMemory, Options, Platform, System, TaskRunner, extract_zip};
use wie_core_arm::{Allocator, ArmCore};
use wie_jvm_support::JvmSupport;
use wie_util::{Result, WieError, write_generic};

use crate::{
    adf::{KtfAdf, class_files, find_client_bin, validate_client_bin},
    runtime::{KtfJvmSupport, KtfJvmThreadContext},
};

pub const IMAGE_BASE: u32 = 0x100000;

fn is_clet_mode(main_class_name: &str) -> bool {
    main_class_name == "Clet"
}

struct KtfTaskRunner {
    core: ArmCore,
}

#[async_trait::async_trait]
impl TaskRunner for KtfTaskRunner {
    async fn run(&self, mut future: Pin<Box<dyn Future<Output = Result<()>> + Send>>) -> Result<()> {
        let mut core = self.core.clone();
        let ptr_thread_context = Allocator::alloc(&mut core, size_of::<KtfJvmThreadContext>() as u32)?;
        write_generic(&mut core, ptr_thread_context, KtfJvmThreadContext::zeroed())?;

        let mut poll_core = self.core.clone();
        let result = self
            .core
            .run_in_thread(move || {
                poll_fn(move |context| {
                    // KTF's first native init argument points at this cell and dereferences it for each stack check and try block.
                    if let Err(error) = KtfJvmSupport::set_current_thread_context(&mut poll_core, ptr_thread_context) {
                        return Poll::Ready(Err(error));
                    }

                    future.as_mut().poll(context)
                })
            })?
            .await;

        Allocator::free(&mut core, ptr_thread_context, size_of::<KtfJvmThreadContext>() as u32)?;

        result
    }
}

pub struct KtfEmulator {
    core: ArmCore,
    system: System,
}

impl KtfEmulator {
    pub fn from_archive(
        platform: Box<dyn Platform>,
        files: BTreeMap<String, Vec<u8>>,
        additional_archives: Vec<BTreeMap<String, Vec<u8>>>,
        options: Options,
    ) -> Result<Self> {
        let adf = files
            .get("__adf__")
            .ok_or_else(|| WieError::FatalError("Missing __adf__ in KTF archive".into()))?;
        let adf = KtfAdf::parse(adf);

        tracing::info!("Loading app {}, pid {}, mclass {}", adf.aid, adf.pid, adf.mclass);
        if let Some((width, height)) = adf.display_size
            && let Err(error) = platform.screen().resize(width, height)
        {
            tracing::warn!("Ignoring unsupported display size {width}x{height}: {error}");
        }

        // The jar is named after the AID; an archive repacked by hand may carry it under another
        // name (박정석_영웅탄생: AID 01035248, jar 010100D5.jar), and a lone jar is still the title.
        let jar_filename = format!("{}.jar", adf.aid);
        let jar_filename = if files.contains_key(&jar_filename) {
            jar_filename
        } else {
            let mut jars = files.keys().filter(|x| x.ends_with(".jar"));
            match (jars.next(), jars.next()) {
                (Some(only), None) => {
                    tracing::info!("Archive has no {jar_filename}; loading its only jar {only}");
                    only.clone()
                }
                _ => jar_filename,
            }
        };

        Self::load(
            platform,
            &jar_filename,
            adf,
            files.iter().chain(additional_archives.iter().flatten()),
            options,
        )
    }

    pub fn from_jar(platform: Box<dyn Platform>, jar_filename: &str, jar: Vec<u8>, pid: &str, aid: &str, options: Options) -> Result<Self> {
        // A standalone JAR has no ADF, so the MIDlet-1 attribute of its manifest names the entry point.
        // Manifest lines longer than 72 bytes continue on the next line after a leading space.
        let manifest = extract_zip(&jar)?
            .into_iter()
            .find(|(path, _)| path.eq_ignore_ascii_case("META-INF/MANIFEST.MF"))
            .map(|(_, data)| String::from_utf8_lossy(&data).replace("\r\n ", "").replace("\n ", ""))
            .unwrap_or_default();
        let mclass = manifest
            .lines()
            .find_map(|line| line.strip_prefix("MIDlet-1:")?.split(',').nth(2))
            .unwrap_or_default()
            .trim()
            .to_owned();
        let files = [(jar_filename.to_owned(), jar)].into_iter().collect::<BTreeMap<_, _>>();

        let adf = KtfAdf {
            name: String::new(),
            aid: aid.to_owned(),
            pid: pid.to_owned(),
            mclass,
            display_size: None,
            slvl: None,
        };

        Self::load(platform, jar_filename, adf, &files, options)
    }

    pub fn loadable_archive(files: &BTreeMap<String, Vec<u8>>) -> bool {
        files.contains_key("__adf__")
    }

    pub fn archive_title(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        let title = KtfAdf::parse(files.get("__adf__")?).name;
        (!title.is_empty()).then_some(title)
    }

    pub fn archive_id(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
        let id = KtfAdf::parse(files.get("__adf__")?).pid;
        (!id.is_empty()).then_some(id)
    }

    pub fn archive_icon(files: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
        files.get("big.icon").cloned()
    }

    pub fn loadable_jar(jar: &[u8]) -> bool {
        find_client_bin(jar).is_ok()
    }

    pub fn validate_archive(files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
        let adf = files
            .get("__adf__")
            .ok_or_else(|| WieError::FatalError("Missing __adf__ in KTF archive".into()))?;
        let jar_filename = format!("{}.jar", KtfAdf::parse(adf).aid);
        let (_, jar) = files
            .iter()
            .find(|(path, _)| path.trim_start_matches("P/") == jar_filename)
            .ok_or_else(|| WieError::FatalError(format!("Missing {jar_filename} in KTF archive")))?;
        Self::validate_jar(jar)
    }

    pub fn validate_jar(jar: &[u8]) -> Result<()> {
        let (_, client_bin) = find_client_bin(jar)?;
        validate_client_bin(&client_bin)
    }

    // Later files replace earlier ones that map to the same guest path.
    fn load<'a>(
        platform: Box<dyn Platform>,
        jar_filename: &str,
        adf: KtfAdf,
        files: impl IntoIterator<Item = (&'a String, &'a Vec<u8>)>,
        options: Options,
    ) -> Result<Self> {
        let phone_number = options.phone_number.clone().unwrap_or_else(|| DEFAULT_PHONE_NUMBER.into());
        let mut core = ArmCore::new(options)?;
        let system = System::new(platform, &adf.pid, &adf.aid, KtfTaskRunner { core: core.clone() });

        let mut jar_classes = Vec::new();
        for (path, data) in files {
            if path == jar_filename {
                jar_classes = class_files(data).unwrap_or_default();
            }
            // Bundled app files live under "P/" — some archives use lowercase "p/" (놈3).
            let path = path.trim_start_matches("P/").trim_start_matches("p/");
            if path == jar_filename {
                Self::validate_jar(data)?;
            }
            system.filesystem().add_virtual(path, data.clone());
        }

        Allocator::init(&mut core)?;

        let mut core_clone = core.clone();
        let system_clone = system.clone();
        let jar_filename_clone = jar_filename.to_owned();
        system.spawn(async move || Self::start(&mut core_clone, &system_clone, jar_filename_clone, adf, &phone_number, jar_classes).await);

        Ok(Self { core, system })
    }

    #[tracing::instrument(name = "start", skip_all)]
    async fn start(
        core: &mut ArmCore,
        system: &System,
        jar_filename: String,
        adf: KtfAdf,
        phone_number: &str,
        class_files: Vec<String>,
    ) -> Result<()> {
        let mut properties = vec![("wie.phoneNumber", phone_number)];
        if let Some(slvl) = &adf.slvl {
            properties.push(("wie.slvl", slvl));
        }
        let (jvm, class_loader) = KtfJvmSupport::init(core, system, Some(&jar_filename), &properties).await?;

        // The client's compiled copy of a class comes before a class file of the same name: the
        // loader asks its parent, the jar, first. 셔터-영혼의울림, 헬싱 and 삼국지 영걸전 ship the SDK's
        // `Clet` bridge (a Jlet whose methods are native) as bytecode beside the client that compiles it.
        for class_file in class_files {
            let name = JavaLangString::from_rust_string(&jvm, &class_file).await;
            let compiled: JvmResult<ClassInstanceRef<Class>> = match name {
                Ok(name) => {
                    jvm.invoke_virtual(
                        &class_loader,
                        "net/wie/KtfClassLoader",
                        "findClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        (name,),
                    )
                    .await
                }
                Err(x) => Err(x),
            };
            if let Err(x) = compiled {
                return Err(JvmSupport::to_wie_err(&jvm, x).await);
            }
        }
        let clet_mode = is_clet_mode(&adf.mclass);

        if adf.mclass.is_empty() {
            return Err(WieError::FatalError("Main class not found".into()));
        }

        let main_class_name = adf.mclass.replace('.', "/");

        let main_class_name_java = JavaLangString::from_rust_string(&jvm, &main_class_name).await.unwrap();
        // Report a load failure (e.g. a bytecode-only main class, which KTF
        // cannot run yet) as an error instead of aborting the emulator.
        let main_class = jvm
            .invoke_virtual(
                &class_loader,
                "net/wie/KtfClassLoader",
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                (main_class_name_java.clone(),),
            )
            .await;
        let _main_class: Box<dyn ClassInstance> = match main_class {
            Ok(x) => x,
            Err(x) => return Err(JvmSupport::to_wie_err(&jvm, x).await),
        };

        let mut args_array = jvm.instantiate_array("Ljava/lang/String;", 1).await.unwrap();
        jvm.store_array(&mut args_array, 0, vec![main_class_name_java]).await.unwrap();
        let result: JvmResult<()> = jvm
            .invoke_static("org/kwis/msp/lcdui/Main", "main", "([Ljava/lang/String;)V", (args_array,))
            .await;

        if let Err(x) = result {
            return Err(JvmSupport::to_wie_err(&jvm, x).await);
        }

        if clet_mode && let Err(x) = KtfJvmSupport::disable_midp_paint(&jvm).await {
            return Err(JvmSupport::to_wie_err(&jvm, x).await);
        }

        Ok(())
    }
}

impl Emulator for KtfEmulator {
    fn is_preparing(&self) -> bool {
        self.core.is_preparing()
    }

    fn handle_event(&mut self, event: Event) {
        self.system.event_queue().push(event)
    }

    fn tick(&mut self) -> Result<()> {
        self.system.tick()
    }

    fn memory(&mut self) -> Option<&mut dyn GuestMemory> {
        Some(&mut self.core)
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc};
    use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

    use test_utils::TestPlatform;
    use wie_backend::{System, YieldFuture};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, WieError};

    use super::{KtfJvmSupport, KtfTaskRunner};

    #[test]
    fn switches_jvm_thread_context_between_tasks() -> Result<()> {
        let mut core = ArmCore::new(wie_backend::Options::default())?;
        Allocator::init(&mut core)?;

        let system = System::new(Box::new(TestPlatform::new()), "", "", KtfTaskRunner { core: core.clone() });
        let contexts = Arc::new([AtomicU32::new(0), AtomicU32::new(0)]);
        let completed = Arc::new(AtomicUsize::new(0));

        for index in 0..2 {
            let core = core.clone();
            let contexts = contexts.clone();
            let completed = completed.clone();
            system.spawn(async move || {
                let before = KtfJvmSupport::current_thread_context(&core)?;
                YieldFuture::new().await;
                let after = KtfJvmSupport::current_thread_context(&core)?;
                if before != after {
                    return Err(WieError::FatalError("KTF JVM thread context changed while the task was suspended".into()));
                }

                contexts[index].store(before, Ordering::Relaxed);
                completed.fetch_add(1, Ordering::Relaxed);

                Ok(())
            });
        }

        while completed.load(Ordering::Relaxed) != 2 {
            system.tick()?;
        }

        let first = contexts[0].load(Ordering::Relaxed);
        let second = contexts[1].load(Ordering::Relaxed);
        assert_ne!(first, 0);
        assert_ne!(second, 0);
        assert_ne!(first, second);

        Ok(())
    }
}
