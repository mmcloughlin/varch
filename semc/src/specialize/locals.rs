//! Tracks the value of each local variable while a subprogram is specialized.
//!
//! Specialization substitutes an encoding's fixed bits into the pseudocode, so
//! most locals have a known value by the time they are read. This module holds
//! those values under the pseudocode's own names, and applies ASL's scoping
//! rules to decide which declaration a name refers to.

use std::collections::HashMap;

use crate::ir::Name;
use crate::value::Value;

/// What a declared name holds.
///
/// ASL declares a name before assigning it, so a declared name may still be
/// unassigned.
#[derive(Debug, Clone)]
enum Declared {
    Unassigned,
    Value(Value),
}

/// Whether names outside a scope are visible from inside it.
///
/// A block is transparent. A subprogram is opaque, so a lookup inside it never
/// reaches its caller's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visibility {
    Transparent,
    Opaque,
}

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

/// The local variables of the subprogram being specialized.
///
/// A stack of scopes, one per block open inside the subprogram, searched from
/// the innermost outward.
#[derive(Debug)]
pub(super) struct Locals {
    scopes: Vec<Scope>,
}

/// The result of looking a name up.
///
/// A name this subprogram does not declare is `Absent`, machine state and
/// global constants included. The caller decides which it is.
#[derive(Debug, Clone, Copy)]
pub(super) enum Local<'a> {
    Absent,
    /// Declared, but nothing has assigned it yet.
    Unassigned,
    Held(&'a Value),
}

impl Locals {
    pub(super) fn new() -> Locals {
        // The subprogram's own scope is the outermost one, and is opaque.
        Locals {
            scopes: vec![Scope::new(Visibility::Opaque)],
        }
    }

    /// Sets the value of a name, in the scope that declares it.
    pub(super) fn set(&mut self, name: &str, value: Value) {
        // ASL rejects a declaration that shadows, so a name found further out
        // is the same variable rather than one this block redeclares. A name
        // declared nowhere is new, and belongs to the innermost scope, which is
        // how a loop index and a subprogram's arguments arrive.
        let holder = self.holder(name).unwrap_or(self.scopes.len() - 1);
        self.scopes[holder]
            .declared
            .insert(name.to_string(), Declared::Value(value));
    }

    /// Declares a name as unassigned, as `var x : bits(8);` does.
    pub(super) fn declare(&mut self, name: &str) {
        self.innermost()
            .declared
            .insert(name.to_string(), Declared::Unassigned);
    }

    pub(super) fn get(&self, name: &str) -> Local<'_> {
        self.holder(name)
            .and_then(|scope| self.scopes[scope].declared.get(name))
            .map_or(Local::Absent, |declared| match declared {
                Declared::Unassigned => Local::Unassigned,
                Declared::Value(value) => Local::Held(value),
            })
    }

    /// Opens a scope for a block: a conditional's arm or a loop body.
    pub(super) fn enter_block(&mut self) {
        self.scopes.push(Scope::new(Visibility::Transparent));
    }

    /// Closes the scope [`Locals::enter_block`] opened, discarding its names.
    pub(super) fn leave_block(&mut self) {
        self.scopes.pop().expect("a block was opened");
        assert!(!self.scopes.is_empty(), "the outermost scope was left");
    }

    fn holder(&self, name: &str) -> Option<usize> {
        for (position, scope) in self.scopes.iter().enumerate().rev() {
            if scope.declared.contains_key(name) {
                return Some(position);
            }

            // Nothing outside an opaque scope is visible, so the search stops.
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

    fn held(locals: &Locals, name: &str) -> Option<Value> {
        match locals.get(name) {
            Local::Held(value) => Some(value.clone()),
            Local::Absent | Local::Unassigned => None,
        }
    }

    /// A block's names go out of scope with it, and a write to a name from
    /// outside the block reaches past it.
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
}
