//! Tracks the value of each local variable while pseudocode is specialized.
//!
//! Specialization substitutes an encoding's fixed bits into the pseudocode, so
//! most locals have a known value by the time they are read. This module holds
//! those values under the pseudocode's own names, and applies ASL's scoping
//! rules to decide which declaration a name refers to.

use std::collections::HashMap;

use crate::ir::Name;
use crate::value::Value;

/// The names one block declares, and what each holds.
type Scope = HashMap<Name, Value>;

/// One subprogram's scopes, innermost last.
///
/// ASL gives a subprogram no view of its caller's names, so a frame is the
/// whole of what a lookup searches, and the whole of what a conditional's arm
/// can change.
#[derive(Debug, Clone)]
pub(super) struct Frame {
    scopes: Vec<Scope>,
}

impl Frame {
    /// A frame holding one scope, for the subprogram's own body.
    fn new() -> Frame {
        Frame {
            scopes: vec![Scope::new()],
        }
    }

    /// The value a name holds, or none where the subprogram declares no such
    /// name.
    pub(super) fn get(&self, name: &str) -> Option<&Value> {
        self.scopes[self.holder(name)?].get(name)
    }

    /// The names this frame and another hold different values for, in no
    /// particular order.
    pub(super) fn differences<'a>(&'a self, other: &Frame) -> Vec<&'a Name> {
        self.scopes
            .iter()
            .flat_map(Scope::keys)
            .filter(|name| self.get(name) != other.get(name))
            .collect()
    }

    /// Sets the value of a name, in the scope that declares it.
    fn set(&mut self, name: &str, value: Value) {
        // ASL rejects a declaration that shadows, so a name found further out
        // is the same variable rather than one this block redeclares. A name
        // declared nowhere is new, and belongs to the innermost scope, which is
        // how a loop index and a subprogram's arguments arrive.
        let holder = self.holder(name).unwrap_or(self.scopes.len() - 1);
        self.scopes[holder].insert(name.to_string(), value);
    }

    /// Opens a scope, which a block's declarations go into.
    fn enter_scope(&mut self) {
        self.scopes.push(Scope::new());
    }

    /// Closes the innermost scope, discarding its names.
    fn leave_scope(&mut self) {
        self.scopes.pop().expect("a scope was entered");
        assert!(!self.scopes.is_empty(), "the frame's own scope was left");
    }

    /// Reports whether a block is open in the frame.
    fn has_open_block(&self) -> bool {
        self.scopes.len() > 1
    }

    /// The scope a name refers to under ASL's scoping rule, searched from the
    /// innermost outward.
    fn holder(&self, name: &str) -> Option<usize> {
        self.scopes
            .iter()
            .rposition(|scope| scope.contains_key(name))
    }
}

/// The local variables in view where specialization has reached.
///
/// A stack of frames, one per subprogram inlined, each a stack of the scopes
/// its blocks opened.
#[derive(Debug)]
pub(super) struct Locals {
    frames: Vec<Frame>,
}

impl Locals {
    pub(super) fn new() -> Locals {
        // The outermost frame encloses every subprogram entered, so leaving
        // one always leaves a frame behind.
        Locals {
            frames: vec![Frame::new()],
        }
    }

    /// Sets the value of a name, in the scope that declares it.
    pub(super) fn set(&mut self, name: &str, value: Value) {
        self.frame_mut().set(name, value);
    }

    /// The value a name holds, or none where no visible scope declares it.
    ///
    /// Such a name, a global for instance, is the caller's to resolve.
    pub(super) fn get(&self, name: &str) -> Option<&Value> {
        self.frame().get(name)
    }

    /// The frame specialization is in, to specialize an arm from and compare
    /// an arm against.
    pub(super) fn capture(&self) -> Frame {
        self.frame().clone()
    }

    /// Puts a captured frame back, discarding what the arms did to it.
    pub(super) fn restore(&mut self, frame: Frame) {
        *self.frame_mut() = frame;
    }

    /// Opens a scope for a block: a conditional's arm or a loop body.
    pub(super) fn enter_block(&mut self) {
        self.frame_mut().enter_scope();
    }

    /// Closes the scope [`Locals::enter_block`] opened, discarding its names.
    pub(super) fn leave_block(&mut self) {
        self.frame_mut().leave_scope();
    }

    /// Opens a frame for a subprogram: the caller's names are outside it.
    pub(super) fn enter_subprogram(&mut self) {
        self.frames.push(Frame::new());
    }

    /// Closes the frame [`Locals::enter_subprogram`] opened, discarding its
    /// names.
    pub(super) fn leave_subprogram(&mut self) {
        let left = self.frames.pop().expect("a subprogram was entered");
        assert!(
            !left.has_open_block(),
            "a block was left open where a subprogram ended"
        );
        assert!(!self.frames.is_empty(), "the outermost frame was left");
    }

    fn frame(&self) -> &Frame {
        self.frames.last().expect("a frame is always open")
    }

    fn frame_mut(&mut self) -> &mut Frame {
        self.frames.last_mut().expect("a frame is always open")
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
