//! What each source local holds while a subprogram is specialized.
//!
//! ASL has no closures, so a subprogram sees its own locals and the machine's
//! state and nothing else. Inlining pushes a frame, and popping it is what
//! stops a callee's names escaping into its caller.
//!
//! The machine's state is not here. A name no frame holds is resolved against
//! the program's own declarations instead.

use std::collections::HashMap;

use crate::ir::Name;
use crate::value::Value;

/// What one declared name holds.
#[derive(Debug, Clone)]
enum Declared {
    /// Nothing, until something assigns it.
    Unassigned,
    Value(Value),
}

/// The locals of one subprogram.
#[derive(Debug, Default, Clone)]
struct Frame {
    declared: HashMap<Name, Declared>,
}

/// The locals of each subprogram being specialized, innermost first.
#[derive(Debug, Default)]
pub(super) struct Locals {
    /// The subprogram being specialized.
    frame: Frame,
    /// The ones it was inlined into, outermost first.
    enclosing: Vec<Frame>,
}

/// What a name is in the subprogram being specialized.
#[derive(Debug, Clone, Copy)]
pub(super) enum Local<'a> {
    /// Not a local of this subprogram.
    Absent,
    /// Declared, and holding nothing until something assigns it.
    Unassigned,
    Held(&'a Value),
}

impl Locals {
    /// The locals of a subprogram nothing has been bound in yet.
    pub(super) fn new() -> Locals {
        Locals::default()
    }

    /// Record what a name holds.
    pub(super) fn set(&mut self, name: &str, value: Value) {
        self.frame
            .declared
            .insert(name.to_string(), Declared::Value(value));
    }

    /// Introduce a name that holds nothing until something assigns it.
    ///
    /// The architecture writes this constantly: `var result : bits(N);` on the
    /// line before the assignment that decides it.
    pub(super) fn declare(&mut self, name: &str) {
        self.frame
            .declared
            .insert(name.to_string(), Declared::Unassigned);
    }

    /// What a name is in the subprogram being specialized.
    pub(super) fn get(&self, name: &str) -> Local<'_> {
        match self.frame.declared.get(name) {
            None => Local::Absent,
            Some(Declared::Unassigned) => Local::Unassigned,
            Some(Declared::Value(value)) => Local::Held(value),
        }
    }

    /// Open a frame for a callee's own locals.
    pub(super) fn push(&mut self) {
        let caller = std::mem::take(&mut self.frame);
        self.enclosing.push(caller);
    }

    /// Close a callee's frame, which is what stops its names escaping.
    pub(super) fn pop(&mut self) {
        self.frame = self.enclosing.pop().expect("a frame was opened");
    }
}

#[cfg(test)]
mod tests {
    use super::{Local, Locals};
    use crate::value::Value;

    /// The value a name holds in the frame that is open.
    fn held(locals: &Locals, name: &str) -> Option<Value> {
        match locals.get(name) {
            Local::Held(value) => Some(value.clone()),
            Local::Absent | Local::Unassigned => None,
        }
    }

    /// Two subprograms both calling something `result` is ordinary, and a
    /// callee reading its caller's value would still type check and print.
    #[test]
    fn test_frame_confines_locals() {
        let mut locals = Locals::new();
        locals.set("result", Value::Bool(true));
        locals.push();
        assert_eq!(held(&locals, "result"), None);
        locals.set("result", Value::Bool(false));
        locals.pop();
        assert_eq!(held(&locals, "result"), Some(Value::Bool(true)));
    }
}
