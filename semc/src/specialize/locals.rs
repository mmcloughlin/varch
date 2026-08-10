//! What each source local holds while a subprogram is specialized.
//!
//! Scopes nest, and a lookup searches outward through them. A subprogram's own
//! scope is where that stops: ASL has no closures, so a callee sees its own
//! locals and the machine's state and nothing else. A block's scope shows
//! through, and the names it introduces go out of scope at its end.
//!
//! The machine's state is not here. A name no scope holds is resolved against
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

/// Whether a lookup passes out of a scope into the ones around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visibility {
    /// A block, which the scopes around it show through.
    Transparent,
    /// A subprogram, which nothing outside is visible through.
    Opaque,
}

/// The names one scope declares.
#[derive(Debug)]
struct Scope {
    declared: HashMap<Name, Declared>,
    visibility: Visibility,
}

impl Scope {
    fn new(visibility: Visibility) -> Scope {
        Scope {
            declared: HashMap::new(),
            visibility,
        }
    }
}

/// The scopes open while a subprogram is specialized, outermost first.
#[derive(Debug)]
pub(super) struct Locals {
    scopes: Vec<Scope>,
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
        Locals {
            scopes: vec![Scope::new(Visibility::Opaque)],
        }
    }

    /// Records what a name holds, where the name is already bound.
    ///
    /// A name bound nowhere is introduced in the innermost scope, which is how
    /// a loop index and a callee's arguments arrive.
    pub(super) fn set(&mut self, name: &str, value: Value) {
        let holder = self.holder(name).unwrap_or(self.scopes.len() - 1);
        self.scopes[holder]
            .declared
            .insert(name.to_string(), Declared::Value(value));
    }

    /// Introduces a name that holds nothing until something assigns it.
    ///
    /// The architecture writes this constantly: `var result : bits(N);` on the
    /// line before the assignment that decides it.
    pub(super) fn declare(&mut self, name: &str) {
        self.innermost()
            .declared
            .insert(name.to_string(), Declared::Unassigned);
    }

    /// Returns what a name is in the subprogram being specialized.
    pub(super) fn get(&self, name: &str) -> Local<'_> {
        self.holder(name)
            .and_then(|scope| self.scopes[scope].declared.get(name))
            .map_or(Local::Absent, |declared| match declared {
                Declared::Unassigned => Local::Unassigned,
                Declared::Value(value) => Local::Held(value),
            })
    }

    /// Opens the scope of a subprogram being inlined.
    pub(super) fn enter_frame(&mut self) {
        self.scopes.push(Scope::new(Visibility::Opaque));
    }

    /// Closes the scope of a subprogram, which is what stops its names
    /// escaping into its caller.
    pub(super) fn leave_frame(&mut self) {
        self.leave(Visibility::Opaque);
    }

    /// Opens the scope of a block, such as a conditional's arm or a loop body.
    pub(super) fn enter_block(&mut self) {
        self.scopes.push(Scope::new(Visibility::Transparent));
    }

    /// Closes the scope of a block, discarding the names it introduced.
    pub(super) fn leave_block(&mut self) {
        self.leave(Visibility::Transparent);
    }

    /// Discards the innermost scope, which has to be the one the caller opened.
    fn leave(&mut self, visibility: Visibility) {
        let scope = self.scopes.pop().expect("a scope was opened");
        assert_eq!(scope.visibility, visibility, "scopes left out of order");
        assert!(!self.scopes.is_empty(), "the outermost scope was left");
    }

    /// Returns which scope binds a name, searching outward as far as the
    /// subprogram's own.
    fn holder(&self, name: &str) -> Option<usize> {
        for (position, scope) in self.scopes.iter().enumerate().rev() {
            if scope.declared.contains_key(name) {
                return Some(position);
            }
            if scope.visibility == Visibility::Opaque {
                break;
            }
        }
        None
    }

    fn innermost(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("a scope is always open")
    }
}

#[cfg(test)]
mod tests {
    use super::{Local, Locals};
    use crate::value::Value;

    /// Returns the value a name holds, where it holds one.
    fn held(locals: &Locals, name: &str) -> Option<Value> {
        match locals.get(name) {
            Local::Held(value) => Some(value.clone()),
            Local::Absent | Local::Unassigned => None,
        }
    }

    /// A block's own names go out of scope with it, where an assignment to a
    /// name from outside the block stands.
    #[test]
    fn test_block_scopes_its_names() {
        let mut locals = Locals::new();
        locals.set("outer", Value::Bool(true));
        locals.enter_block();
        locals.set("inner", Value::Bool(true));
        locals.set("outer", Value::Bool(false));
        locals.leave_block();
        assert_eq!(held(&locals, "inner"), None);
        assert_eq!(held(&locals, "outer"), Some(Value::Bool(false)));
    }

    /// Two subprograms both calling something `result` is ordinary, and a
    /// callee reading its caller's value would still type check and print.
    #[test]
    fn test_frame_confines_locals() {
        let mut locals = Locals::new();
        locals.set("result", Value::Bool(true));
        locals.enter_frame();
        assert_eq!(held(&locals, "result"), None);
        locals.set("result", Value::Bool(false));
        locals.leave_frame();
        assert_eq!(held(&locals, "result"), Some(Value::Bool(true)));
    }

    /// A block inside a subprogram sees the subprogram's names, where the
    /// subprogram does not see its caller's.
    #[test]
    fn test_block_sees_through_and_frame_does_not() {
        let mut locals = Locals::new();
        locals.set("caller", Value::Bool(true));
        locals.enter_frame();
        locals.set("callee", Value::Bool(true));
        locals.enter_block();
        assert_eq!(held(&locals, "callee"), Some(Value::Bool(true)));
        assert_eq!(held(&locals, "caller"), None);
        locals.leave_block();
        locals.leave_frame();
    }
}
