//! Emit Rust code from the [`crate::schema`] IR.

use std::io::{self, Write};

use crate::schema::Module;

/// Write the generated Rust source for `module` to `out`.
pub fn emit(_out: &mut dyn Write, _module: &Module) -> io::Result<()> {
    // TODO: implement
    Ok(())
}
