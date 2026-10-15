(** Export a type-checked ASL program as JSON.

    Type checks the files named on the command line together, as
    [aslref --no-exec --version-eac1] does, and writes the result to the
    path given by [--output]: one JSON value per line, the static
    environment first and then one declaration.

    A file given with [--patch] replaces the declarations it names rather
    than adding to them, as [aslref --patch] does, so it has to follow the
    files it replaces.

    Where the reference's own dumps carry the tree alone, this carries the
    static environment with it and the type inferred for every
    expression. *)

open Asllib

let usage = "Usage: aslexport --output FILE FILE.asl... [--patch FILE.asl]..."

(* Type checking configuration. *)

(* The reference's own arguments, so that a default which moves upstream
   moves here too. *)
let args =
  Runner.
    {
      default_args with
      (* The dialect the bundle is type-checked in. *)
      asl1_revision = AST.EAC1;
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
  let err_buffer = Option.map snd args.Runner.capture_output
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

(* An input file, and what it does to the tree built from the files named
   before it. *)
type input = Source of string | Patch of string

let path_of_input = function Source path -> path | Patch path -> path

(* Fail unless every global a patch defines replaces one already declared.
   A patch that matches nothing is appended without complaint, leaving the
   declaration it meant to replace in the tree, and nothing downstream can
   tell that apart from a patch that was never given. *)
let check_patch_replaces path ~src ~patches =
  let declared =
    src |> List.map ASTUtils.identifier_of_decl |> ASTUtils.ISet.of_list
  in
  let missing =
    patches |> List.map ASTUtils.identifier_of_decl
    |> List.filter (fun name -> not (ASTUtils.ISet.mem name declared))
  in
  if not (List.is_empty missing) then begin
    Printf.eprintf "aslexport: patch %S replaces nothing declared: %s\n%!" path
      (String.concat ", " missing);
    exit 1
  end

let parse_files inputs =
  let parser_config =
    Builder.
      {
        v0_use_split_chunks = args.Runner.v0_use_split_chunks;
        version_eac1 =
          (match args.Runner.asl1_revision with
          | AST.EAC1 -> true
          | AST.EAC2 | AST.DEV -> false);
      }
  in
  let add input asts =
    let path = path_of_input input in
    let this = Builder.from_file ~parser_config `ASLv1 path in
    match input with
    | Source _ -> List.rev_append this asts
    | Patch _ ->
        check_patch_replaces path ~src:asts ~patches:this;
        ASTUtils.patch ~src:asts ~patches:this
  in
  (* A right fold over the reversed list walks the files in command line
     order. That is what the reference does, and a patch depends on it:
     what it replaces is the tree built from the files named to its
     left. *)
  List.fold_right add inputs []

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
  let err_buffer = ErrorConfig.err_buffer
  let check = args.Runner.strictness
  let print_typed = args.Runner.print_typed
  let use_field_getter_extension = args.Runner.use_field_getter_extension
  let override_mode = args.Runner.override_mode

  let fine_grained_side_effects =
    args.Runner.use_fine_grained_side_effects
    || args.Runner.use_conflicting_side_effects_extension

  let use_conflicting_side_effects_extension =
    args.Runner.use_conflicting_side_effects_extension

  let asl1_revision = args.Runner.asl1_revision
end

module Annotate = Typing.Annotate (TypingConfig)

(* Driver. *)

let () =
  let output = ref "" in
  (* Inputs accumulate in reverse and stay that way, which is the order
     [parse_files] expects. *)
  let inputs = ref [] in
  let push input = inputs := input :: !inputs in
  let spec =
    [
      ("--output", Arg.Set_string output, "FILE  Write the export to FILE.");
      ( "--patch",
        Arg.String (fun path -> push (Patch path)),
        "FILE  Replace declarations with those in FILE." );
    ]
  in
  Arg.parse spec (fun path -> push (Source path)) usage;
  let inputs = !inputs in
  if String.equal !output "" || List.is_empty inputs then begin
    Arg.usage spec usage;
    exit 1
  end;
  List.iter
    (fun input ->
      let path = path_of_input input in
      if not (Sys.file_exists path) then begin
        Printf.eprintf "aslexport: cannot find file %S\n%!" path;
        exit 1
      end)
    (List.rev inputs);
  let ast, env =
    or_exit @@ fun () ->
    Annotate.type_check_ast (elaborate (parse_files inputs))
  in
  let channel = open_out_bin !output in
  To_json.write channel env ast;
  close_out channel
