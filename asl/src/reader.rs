//! Reader for an exported ASL program.

// The export format is JSON lines, beginning with static typing environment,
// followed by declarations streamed one-per line.

use std::io::BufRead;

use anyhow::{Context, Result};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::ast::{Decl, Identifier, Literal};

/// Static typing environment established by the type checker.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    /// Global constants, with the values they fold to.
    pub constants: IndexMap<Identifier, Literal>,
    /// Overloaded subprograms, each with the names its overloads go by.
    pub overloads: IndexMap<Identifier, Vec<Identifier>>,
}

/// Reader for an exported program.
///
/// Declarations are streamed one per line, arriving in topological order.
#[derive(Debug)]
pub struct Reader<R> {
    environment: Environment,
    lines: std::io::Lines<R>,
    line_number: usize,
    current: String,
}

impl<R: BufRead> Reader<R> {
    /// Open an exported program for reading.
    pub fn open(source: R) -> Result<Reader<R>> {
        let mut lines = source.lines();
        let current = lines
            .next()
            .context("the export is empty; it should begin with the environment")??;
        let environment = read_json(&current).context("reading the environment on line 1")?;
        Ok(Reader {
            environment,
            lines,
            line_number: 1,
            current,
        })
    }

    pub fn environment(&self) -> &Environment {
        &self.environment
    }

    /// The text the most recent declaration was read from, or the
    /// environment's before the first.
    pub fn line(&self) -> &str {
        &self.current
    }
}

impl<R: BufRead> Iterator for Reader<R> {
    type Item = Result<Decl>;

    fn next(&mut self) -> Option<Result<Decl>> {
        self.current = match self.lines.next()? {
            Ok(line) => line,
            Err(err) => return Some(Err(err.into())),
        };
        self.line_number += 1;
        let number = self.line_number;
        Some(
            read_json(&self.current)
                .with_context(|| format!("reading the declaration on line {number}")),
        )
    }
}

/// Deserialize a JSON line, allowing for deeply nested structures.
fn read_json<T: serde::de::DeserializeOwned>(line: &str) -> Result<T> {
    // The entire exported ASL bundle from the MRA contains extreme nesting
    // depth. To handle this, we disable serde_json's recursion limit and use
    // serde_stacker's growable stack.
    let mut deserializer = serde_json::Deserializer::from_str(line);
    deserializer.disable_recursion_limit();
    let value = T::deserialize(serde_stacker::Deserializer::new(&mut deserializer))?;
    // Ensure the deserializer has consumed all input. Error on trailing bytes.
    deserializer.end()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Reader, read_json};
    use crate::ast::{Decl, ExprDesc, Literal, Stmt, SubprogramBody};

    /// One constant and one accessor pair's worth of overloads.
    fn environment() -> Value {
        json!({
            "constants": {"A_CONSTANT": {"int": "7"}},
            "overloads": {"SCR_EL3": ["SCR_EL3", "SCR_EL3-1"]}
        })
    }

    /// `func main() => integer begin return 0; end;`, whose returned
    /// literal carries the type inferred for it.
    fn declaration() -> Value {
        json!({
            "func": {
                "name": "main",
                "parameters": [],
                "args": [],
                "body": {
                    "asl": {
                        "return": {
                            "desc": {"literal": {"int": "0"}},
                            "ty": {
                                "int": {
                                    "well_constrained": [
                                        {"exact": {"desc": {"literal": {"int": "0"}}}}
                                    ]
                                }
                            }
                        }
                    }
                },
                "return_type": {"int": "un_constrained"},
                "subprogram_type": "function",
                "recurse_limit": null,
                "qualifier": null,
                "override_info": null
            }
        })
    }

    fn open() -> Reader<std::io::Cursor<String>> {
        let payload = format!("{}\n{}\n", environment(), declaration());
        Reader::open(std::io::Cursor::new(payload)).expect("the payload opens")
    }

    #[test]
    fn test_reads_the_environment() {
        let reader = open();
        let env = reader.environment();
        assert_eq!(env.constants["A_CONSTANT"], Literal::Int(7.into()));
        assert_eq!(env.overloads["SCR_EL3"], ["SCR_EL3", "SCR_EL3-1"]);
    }

    #[test]
    fn test_reads_the_inferred_type_of_an_expression() {
        let decls: Vec<Decl> = open().map(|decl| decl.expect("a declaration")).collect();
        assert_eq!(decls.len(), 1);
        let Decl::Func(func) = &decls[0] else {
            panic!("expected a subprogram, got {:?}", decls[0]);
        };
        assert_eq!(func.name, "main");
        let SubprogramBody::Asl(body) = &func.body else {
            panic!("expected an ASL body");
        };
        let Stmt::Return(Some(value)) = &**body else {
            panic!("expected a return, got {body:?}");
        };
        assert!(matches!(value.desc, ExprDesc::Literal(Literal::Int(_))));
        assert!(value.ty.is_some(), "the returned literal carries no type");
    }

    #[test]
    fn test_rejects_an_unknown_field() {
        let mut line = declaration();
        line["func"]["inline"] = json!(true);
        let err = read_json::<Decl>(&line.to_string()).expect_err("an unknown field is rejected");
        assert!(
            err.to_string().contains("unknown field `inline`"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_rejects_trailing_bytes() {
        let line = format!("{} and then some", declaration());
        let err = read_json::<Decl>(&line).expect_err("trailing bytes are rejected");
        assert!(
            err.to_string().contains("trailing characters"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_rejects_an_empty_export() {
        let err = Reader::open(&b""[..]).expect_err("an empty export is rejected");
        assert!(err.to_string().contains("empty"), "unexpected error: {err}");
    }
}
