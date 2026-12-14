use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};

use jvm::{ClassDefinition, ClassInstance, Field, JavaValue, Jvm};
use jvm_types::FieldAccessFlags;

use wie_backend::{HeapSlot, JavaHeap};
use wie_util::{Result, WieError};

/// The heap of a RustJava VM, read and written through the VM's own objects and classes. An
/// emulator holds one from its start and attaches the VM once the title's VM is up; clones share it.
#[derive(Clone, Default)]
pub struct RustJavaHeap {
    jvm: Arc<spin::Mutex<Option<Jvm>>>,
}

impl RustJavaHeap {
    pub fn attach(&self, jvm: &Jvm) {
        *self.jvm.lock() = Some(jvm.clone());
    }

    fn jvm(&self) -> Option<Jvm> {
        self.jvm.lock().clone()
    }

    /// The integer fields of `definition` that `is_static` selects, in declaration order.
    fn integer_fields(definition: &dyn ClassDefinition, is_static: bool) -> Vec<(Box<dyn Field>, u8)> {
        definition
            .fields()
            .into_iter()
            .filter(|field| field.access_flags().contains(FieldAccessFlags::STATIC) == is_static)
            .filter_map(|field| {
                let descriptor = *field.descriptor().as_bytes().first()?;
                is_integer(descriptor).then_some((field, descriptor))
            })
            .collect()
    }

    /// The integer instance fields of `instance`, from its own class up to `java/lang/Object`.
    fn instance_fields(jvm: &Jvm, instance: &dyn ClassInstance) -> Vec<(Box<dyn Field>, u8)> {
        let mut fields = Vec::new();
        let mut definition = Some(instance.class_definition());
        while let Some(current) = definition {
            fields.extend(Self::integer_fields(&*current, false));
            definition = current
                .super_class_name()
                .and_then(|name| jvm.get_class(&name))
                .map(|class| class.definition);
        }

        fields
    }

    /// The position of the object with `identity` in `objects`, which are in identity order.
    fn object(objects: &[Box<dyn ClassInstance>], identity: usize) -> Option<usize> {
        objects.binary_search_by_key(&identity, |object| object.identity()).ok()
    }

    fn get(jvm: &Jvm, objects: &[Box<dyn ClassInstance>], slot: &HeapSlot) -> Result<Option<i64>> {
        let value = match slot {
            HeapSlot::Static { class, index } => {
                let Some(class) = jvm.get_class(class) else { return Ok(None) };
                let fields = Self::integer_fields(&*class.definition, true);
                let Some((field, _)) = fields.get(*index as usize) else {
                    return Ok(None);
                };
                class.definition.get_static_field(&**field).map_err(java_error)?
            }
            HeapSlot::Object { identity, index } => {
                let Some(position) = Self::object(objects, *identity) else {
                    return Ok(None);
                };
                let object = &objects[position];
                if let Some(array) = object.as_array_instance() {
                    if *index as usize >= array.length() {
                        return Ok(None);
                    }
                    array.load(*index as usize, 1).map_err(java_error)?.remove(0)
                } else {
                    let fields = Self::instance_fields(jvm, &**object);
                    let Some((field, _)) = fields.get(*index as usize) else {
                        return Ok(None);
                    };
                    object.get_field(&**field).map_err(java_error)?
                }
            }
        };

        Ok(integer(&value).map(|(_, value)| value))
    }
}

impl JavaHeap for RustJavaHeap {
    fn visit_integers(&self, visit: &mut dyn FnMut(HeapSlot, u8, i64)) -> Result<()> {
        let Some(jvm) = self.jvm() else { return Ok(()) };
        for name in jvm.class_names() {
            let Some(class) = jvm.get_class(&name) else { continue };
            for (index, (field, descriptor)) in Self::integer_fields(&*class.definition, true).into_iter().enumerate() {
                let value = class.definition.get_static_field(&*field).map_err(java_error)?;
                if let Some((_, value)) = integer(&value) {
                    visit(
                        HeapSlot::Static {
                            class: name.clone(),
                            index: index as u32,
                        },
                        descriptor,
                        value,
                    );
                }
            }
        }

        for object in jvm.heap_objects() {
            let identity = object.identity();
            if let Some(array) = object.as_array_instance() {
                for (index, value) in array.load(0, array.length()).map_err(java_error)?.iter().enumerate() {
                    // An array holds one element type, so one non-integer element skips it whole.
                    let Some((descriptor, value)) = integer(value) else { break };
                    visit(
                        HeapSlot::Object {
                            identity,
                            index: index as u32,
                        },
                        descriptor,
                        value,
                    );
                }
            } else {
                for (index, (field, descriptor)) in Self::instance_fields(&jvm, &*object).into_iter().enumerate() {
                    if let Some((_, value)) = integer(&object.get_field(&*field).map_err(java_error)?) {
                        visit(
                            HeapSlot::Object {
                                identity,
                                index: index as u32,
                            },
                            descriptor,
                            value,
                        );
                    }
                }
            }
        }

        Ok(())
    }

    fn get_integers(&self, slots: &[HeapSlot]) -> Result<Vec<Option<i64>>> {
        let Some(jvm) = self.jvm() else { return Ok(vec![None; slots.len()]) };
        let objects = jvm.heap_objects();

        slots.iter().map(|slot| Self::get(&jvm, &objects, slot)).collect()
    }

    fn put_integer(&self, slot: &HeapSlot, value: i64) -> Result<bool> {
        let Some(jvm) = self.jvm() else { return Ok(false) };
        match slot {
            HeapSlot::Static { class, index } => {
                let Some(mut class) = jvm.get_class(class) else { return Ok(false) };
                let fields = Self::integer_fields(&*class.definition, true);
                let Some((field, descriptor)) = fields.get(*index as usize) else {
                    return Ok(false);
                };
                class
                    .definition
                    .put_static_field(&**field, java_value(*descriptor, value))
                    .map_err(java_error)?;
            }
            HeapSlot::Object { identity, index } => {
                let objects = jvm.heap_objects();
                let Some(position) = Self::object(&objects, *identity) else {
                    return Ok(false);
                };
                let mut object = objects[position].clone();
                if let Some(array) = object.as_array_instance_mut() {
                    if *index as usize >= array.length() {
                        return Ok(false);
                    }
                    let Some((descriptor, _)) = integer(&array.load(*index as usize, 1).map_err(java_error)?[0]) else {
                        return Ok(false);
                    };
                    array
                        .store(*index as usize, Box::new([java_value(descriptor, value)]))
                        .map_err(java_error)?;
                } else {
                    let fields = Self::instance_fields(&jvm, &*object);
                    let Some((field, descriptor)) = fields.get(*index as usize) else {
                        return Ok(false);
                    };
                    object.put_field(&**field, java_value(*descriptor, value)).map_err(java_error)?;
                }
            }
        }

        Ok(true)
    }
}

fn is_integer(descriptor: u8) -> bool {
    matches!(descriptor, b'Z' | b'B' | b'C' | b'S' | b'I' | b'J')
}

/// The descriptor character and value of an integer.
fn integer(value: &JavaValue) -> Option<(u8, i64)> {
    Some(match value {
        JavaValue::Boolean(x) => (b'Z', i64::from(*x)),
        JavaValue::Byte(x) => (b'B', i64::from(*x)),
        JavaValue::Char(x) => (b'C', i64::from(*x)),
        JavaValue::Short(x) => (b'S', i64::from(*x)),
        JavaValue::Int(x) => (b'I', i64::from(*x)),
        JavaValue::Long(x) => (b'J', *x),
        _ => return None,
    })
}

fn java_value(descriptor: u8, value: i64) -> JavaValue {
    match descriptor {
        b'Z' => JavaValue::Boolean(value != 0),
        b'B' => JavaValue::Byte(value as i8),
        b'C' => JavaValue::Char(value as u16),
        b'S' => JavaValue::Short(value as i16),
        b'J' => JavaValue::Long(value),
        _ => JavaValue::Int(value as i32),
    }
}

fn java_error(error: jvm::JavaError) -> WieError {
    WieError::FatalError(alloc::format!("{error:?}"))
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
    use core::sync::atomic::{AtomicBool, Ordering};

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, HeapSlot, JavaHeap, System};

    use crate::{JvmSupport, RustJavaJvmImplementation};

    use super::RustJavaHeap;

    #[test]
    fn finds_and_changes_array_elements() {
        let system = System::new(Box::new(TestPlatform::new()), "test", "test-aid", DefaultTaskRunner);
        let done = Arc::new(AtomicBool::new(false));
        let (task_system, task_done) = (system.clone(), done.clone());
        system.spawn(async move || {
            let jvm = JvmSupport::new_jvm(&task_system, None, Box::new([]), &[], RustJavaJvmImplementation).await?;
            let heap = RustJavaHeap::default();
            assert_eq!(heap.get_integers(&[HeapSlot::Static { class: "a".into(), index: 0 }])?, [None]);
            heap.attach(&jvm);

            let mut ints = jvm.instantiate_array("I", 3).await.unwrap();
            jvm.store_array(&mut ints, 0, vec![7, 4_000_001, -2]).await.unwrap();
            let mut bytes = jvm.instantiate_array("B", 2).await.unwrap();
            jvm.store_array(&mut bytes, 0, vec![1i8, 2]).await.unwrap();

            let mut found = Vec::new();
            heap.visit_integers(&mut |slot, descriptor, value| {
                if let HeapSlot::Object { identity, .. } = slot
                    && (identity == ints.identity() || identity == bytes.identity())
                {
                    found.push((slot, descriptor, value));
                }
            })?;
            assert_eq!(found.len(), 5);
            let (score, _, _) = found.iter().find(|(_, _, value)| *value == 4_000_001).unwrap().clone();
            let (flag, _, _) = found
                .iter()
                .find(|(_, descriptor, value)| *descriptor == b'B' && *value == 2)
                .unwrap()
                .clone();

            // A value is stored as the slot's type: -1 in a byte array is the byte -1.
            assert!(heap.put_integer(&score, 9999)?);
            assert!(heap.put_integer(&flag, -1)?);
            let values: Vec<i32> = jvm.load_array(&ints, 0, 3).await.unwrap();
            assert_eq!(values, [7, 9999, -2]);
            let values: Vec<i8> = jvm.load_array(&bytes, 0, 2).await.unwrap();
            assert_eq!(values, [1, -1]);
            assert_eq!(heap.get_integers(&[score.clone(), flag])?, [Some(9999), Some(-1)]);

            let HeapSlot::Object { identity, .. } = score else { unreachable!() };
            let gone = HeapSlot::Object { identity, index: 3 };
            assert_eq!(heap.get_integers(&[gone.clone()])?, [None]);
            assert!(!heap.put_integer(&gone, 1)?);

            task_done.store(true, Ordering::SeqCst);
            Ok(())
        });

        for _ in 0..100 {
            system.tick().unwrap();
            if done.load(Ordering::SeqCst) {
                return;
            }
        }
        panic!("the heap test task did not finish");
    }
}
