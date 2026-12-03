use std::any::{Any, TypeId};
use std::collections::HashMap;

/// Per-feature UI state, keyed by type. A feature defines `#[derive(Default)] struct MyState`,
/// reads it in `view` with `s.slots.get::<MyState>()` (`None` until a handler first writes it)
/// and changes it in handlers with `s.slots.get_mut::<MyState>()`.
#[derive(Default)]
pub struct Slots {
    map: HashMap<TypeId, Box<dyn Any>>,
}

impl Slots {
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.map
            .get(&TypeId::of::<T>())
            .and_then(|b| b.downcast_ref::<T>())
    }

    pub fn get_mut<T: Any + Default>(&mut self) -> &mut T {
        self.map
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(T::default()))
            .downcast_mut::<T>()
            .expect("slot holds its own type")
    }
}
