(** JSON encoding of the reference implementation's typed ASL tree.

    The shapes are the ones serde derives by default, so a Rust reader
    deserializes the tree from its own type definitions. *)

open Asllib

val write : out_channel -> StaticEnv.global -> AST.t -> unit
(** Write a type-checked program as JSON Lines: the static environment
    first, then one declaration per line. Does not flush, so the caller
    closes the channel.

    Declarations arrive in the order type checking returns them, which is
    topologically sorted, so a definition precedes its uses. Pragmas are
    absent: the reference's type checker drops them.

    The environment carries each global constant with the value it folded
    to and the runtime names of each overloaded subprogram. Every
    declaration carries the type inferred for each expression within it. *)
