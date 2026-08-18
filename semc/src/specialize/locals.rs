//! Tracks the value of each local variable while pseudocode is specialized.
//!
//! Specialization substitutes an encoding's fixed bits into the pseudocode, so
//! most locals have a known value by the time they are read. This module holds
//! those values under the pseudocode's own names, and applies ASL's scoping
//! rules to decide which declaration a name refers to.

use std::collections::HashMap;

use crate::ir::Name;
use crate::value::Value;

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
    declared: HashMap<Name, Value>,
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

/// The local variables in view where specialization has reached.
///
/// A stack of scopes, arising from entered blocks and inlined subprograms,
/// searched from the innermost outward.
#[derive(Debug)]
pub(super) struct Locals {
    scopes: Vec<Scope>,
}

impl Locals {
    pub(super) fn new() -> Locals {
        // The outermost scope encloses every subprogram entered, and is opaque,
        // so nothing reaches past the first one.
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
        self.scopes[holder].declared.insert(name.to_string(), value);
    }

    /// The value a name holds, or none where no visible scope declares it.
    ///
    /// Such a name, a global for instance, is the caller's to resolve.
    pub(super) fn get(&self, name: &str) -> Option<&Value> {
        let scope = self.holder(name)?;
        self.scopes[scope].declared.get(name)
    }

    /// Opens a scope for a block: a conditional's arm or a loop body.
    pub(super) fn enter_block(&mut self) {
        self.enter_scope(Visibility::Transparent);
    }

    /// Closes the scope [`Locals::enter_block`] opened, discarding its names.
    pub(super) fn leave_block(&mut self) {
        self.leave_scope(Visibility::Transparent);
    }

    /// Opens a scope for a subprogram: the caller's names are outside it.
    pub(super) fn enter_subprogram(&mut self) {
        self.enter_scope(Visibility::Opaque);
    }

    /// Closes the scope [`Locals::enter_subprogram`] opened, discarding its
    /// names.
    pub(super) fn leave_subprogram(&mut self) {
        self.leave_scope(Visibility::Opaque);
    }

    fn enter_scope(&mut self, visibility: Visibility) {
        self.scopes.push(Scope::new(visibility));
    }

    fn leave_scope(&mut self, visibility: Visibility) {
        let exited = self.scopes.pop().expect("a scope was entered");
        assert_eq!(
            exited.visibility, visibility,
            "the scope exited was not the one entered"
        );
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
}

#[cfg(test)]
mod tests {
    use super::Locals;
    use crate::value::Value;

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
        assert_eq!(locals.get("inner"), None);
        assert_eq!(locals.get("outer"), Some(&Value::Bool(false)));
    }

    /// A callee cannot see its caller's names, so a name it sets is its own
    /// and goes out of scope when it returns.
    #[test]
    fn test_subprogram_hides_its_caller() {
        let mut locals = Locals::new();
        locals.set("caller", Value::Bool(true));
        locals.enter_subprogram();
        assert_eq!(locals.get("caller"), None);
        locals.set("caller", Value::Bool(false));
        locals.leave_subprogram();
        assert_eq!(locals.get("caller"), Some(&Value::Bool(true)));
    }
}
