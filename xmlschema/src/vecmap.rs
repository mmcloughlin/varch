use std::ops::{Deref, DerefMut};

pub trait Keyed: std::fmt::Debug + Clone {
    type Key: PartialEq;

    fn with_key(key: Self::Key) -> Self;
    fn key(&self) -> &Self::Key;
}

#[derive(Debug, Clone)]
pub struct VecMap<T: Keyed>(Vec<T>);

impl<T: Keyed> VecMap<T> {
    pub(crate) fn new() -> Self {
        Self(Vec::new())
    }

    pub fn get(&self, key: &T::Key) -> Option<&T> {
        self.0.iter().find(|e| e.key() == key)
    }

    pub(crate) fn get_or_insert_mut(&mut self, key: T::Key) -> &mut T {
        if let Some(i) = self.0.iter().position(|e| *e.key() == key) {
            &mut self.0[i]
        } else {
            self.0.push(T::with_key(key));
            self.0.last_mut().unwrap()
        }
    }
}

impl<T: Keyed> Deref for VecMap<T> {
    type Target = [T];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: Keyed> DerefMut for VecMap<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
