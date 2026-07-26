(** JSON encoding of the reference implementation's typed ASL tree.

    The schema is serde's default, so a Rust reader deserializes it from
    its own type definitions with no conversion code. *)

open Asllib

val write : out_channel -> StaticEnv.global -> AST.t -> unit
(** Write a type-checked program as JSON Lines: the static environment
    first, then one declaration per line, in source order.

    The environment carries each global constant with the value it folded
    to and the runtime names of each overloaded subprogram. Every
    declaration carries the type inferred for each expression within it. *)
