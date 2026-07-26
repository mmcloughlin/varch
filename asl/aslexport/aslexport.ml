(** Export a type-checked ASL program as JSON.

    Type checks the files named on the command line together, as
    [aslref --no-exec --version-eac1] does, and writes the result to the
    path given by [--output]: one JSON value per line, the static
    environment first and then one declaration.

    Where the reference's own dumps carry the tree alone, this carries the
    static environment with it and the type inferred for every
    expression. *)

open Asllib

let usage = "Usage: aslexport --output FILE FILE.asl..."

(* Type checking configuration. *)

(* The reference's own arguments, so that a default which moves upstream
   moves here too. *)
let args =
  Runner.
    {
      default_args with
      (* The dialect the bundle is type-checked in. *)
      version_eac1 = true;
      (* What aslref itself sets when every input file is ASLv1. *)
      no_stdlib0 = true;
      (* Not a printing switch: this is what has the typechecker record
         each node's inferred type and fill in every global's declared
         type, which is the reason this tool exists. *)
      print_typed = true;
    }

(* Reporting. *)

module ErrorConfig = struct
  let output_format = args.Runner.output_format
end

module ErrorPrinter = Error.ErrorPrinter (ErrorConfig)

(* Run [f], reporting an ASL error the way the reference does. Under
   OCAMLRUNPARAM=b the error is left to escape, so a backtrace reaches the
   terminal instead of a tidy message. *)
let or_exit f =
  if Printexc.backtrace_status () then f ()
  else
    match Error.intercept f () with
    | Ok result -> result
    | Error error ->
        ErrorPrinter.eprintln error;
        exit 1

(* Pipeline, following the reference's own [Runner.run_with]. Re-check it
   against that function when the herdtools7 pin moves. *)

let parse_files files =
  let parser_config =
    Builder.
      {
        v0_use_split_chunks = args.Runner.v0_use_split_chunks;
        version_eac1 = args.Runner.version_eac1;
      }
  in
  let add file asts =
    List.rev_append (Builder.from_file ~parser_config `ASLv1 file) asts
  in
  List.fold_right add files []

(* The standard library and the native primitives, which type checking
   needs in scope. The reference adds them at the same point. *)
let elaborate ast =
  let with_stdlib =
    if args.Runner.no_stdlib then ast
    else Builder.with_stdlib ast ~no_stdlib0:args.Runner.no_stdlib0
  in
  if args.Runner.no_primitives then with_stdlib
  else Builder.with_primitives Native.DeterministicBackend.primitives with_stdlib

module TypingConfig = struct
  let output_format = ErrorConfig.output_format
  let check = args.Runner.strictness
  let print_typed = args.Runner.print_typed
  let use_field_getter_extension = args.Runner.use_field_getter_extension
  let override_mode = args.Runner.override_mode

  let fine_grained_side_effects =
    args.Runner.use_fine_grained_side_effects
    || args.Runner.use_conflicting_side_effects_extension

  let use_conflicting_side_effects_extension =
    args.Runner.use_conflicting_side_effects_extension
end

module Annotate = Typing.Annotate (TypingConfig)

(* Driver. *)

let () =
  let output = ref "" in
  let files = ref [] in
  let spec =
    [ ("--output", Arg.Set_string output, "FILE  Write the export to FILE.") ]
  in
  Arg.parse spec (fun file -> files := file :: !files) usage;
  let files = List.rev !files in
  if String.equal !output "" || List.is_empty files then begin
    Arg.usage spec usage;
    exit 1
  end;
  List.iter
    (fun file ->
      if not (Sys.file_exists file) then begin
        Printf.eprintf "aslexport: cannot find file %S\n%!" file;
        exit 1
      end)
    files;
  let ast, env =
    or_exit @@ fun () -> Annotate.type_check_ast (elaborate (parse_files files))
  in
  let channel = open_out_bin !output in
  To_json.write channel env ast;
  close_out channel
