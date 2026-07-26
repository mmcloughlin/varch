(* Every match below is exhaustive with no wildcard and every record is
   destructured naming every field, so a change to the reference's syntax
   tree fails the build rather than being read approximately. Fields that
   are not carried are bound to [_], which makes each omission deliberate.
   The attributes enable both warnings as errors, which dune's release
   profile would not. *)
[@@@warning "@partial-match"]
[@@@warning "@missing-record-field-pattern"]

open Asllib

(* JSON shapes. *)

(* serde reads an enum as a bare string when the variant has no fields, as
   a single-field object when it has one, and as an object holding an
   array when it has several. *)

let unit_variant name : Yojson.Safe.t = `String name
let variant name value : Yojson.Safe.t = `Assoc [ (name, value) ]
let variant_n name values : Yojson.Safe.t = `Assoc [ (name, `List values) ]
let record fields : Yojson.Safe.t = `Assoc fields
let list f items : Yojson.Safe.t = `List (List.map f items)
let string s : Yojson.Safe.t = `String s
let strings names : Yojson.Safe.t = list string names
let option f = function None -> `Null | Some value -> (f value : Yojson.Safe.t)
let pair f g (a, b) : Yojson.Safe.t = `List [ f a; g b ]

(* Leaves. *)

(* The reference renders bitvectors and masks the way ASL writes them,
   inside quotes and with the spacing the source used. The payload
   carries the bits themselves. *)
let keep valid text = String.to_seq text |> Seq.filter valid |> String.of_seq
let bits text = keep (fun c -> c = '0' || c = '1') text
let mask_bits text = keep (fun c -> c = '0' || c = '1' || c = 'x') text

let literal (literal : AST.literal) : Yojson.Safe.t =
  match literal with
  | L_Int value -> variant "int" (`String (Z.to_string value))
  | L_Bool value -> variant "bool" (`Bool value)
  | L_Real value -> variant "real" (`String (Q.to_string value))
  | L_BitVector value ->
      variant "bit_vector" (`String (bits (Bitvector.to_string value)))
  | L_String value -> variant "string" (`String value)
  | L_Label value -> variant "label" (`String value)

let unop (op : AST.unop) : Yojson.Safe.t =
  match op with
  | BNOT -> unit_variant "bnot"
  | NEG -> unit_variant "neg"
  | NOT -> unit_variant "not"

let binop (op : AST.binop) : Yojson.Safe.t =
  unit_variant
    (match op with
    | `AND -> "and"
    | `BAND -> "band"
    | `BEQ -> "beq"
    | `BOR -> "bor"
    | `DIV -> "div"
    | `DIVRM -> "divrm"
    | `XOR -> "xor"
    | `EQ -> "eq"
    | `GT -> "gt"
    | `GE -> "ge"
    | `IMPL -> "impl"
    | `LT -> "lt"
    | `LE -> "le"
    | `MOD -> "mod"
    | `SUB -> "sub"
    | `MUL -> "mul"
    | `NE -> "ne"
    | `OR -> "or"
    | `ADD -> "add"
    | `RDIV -> "rdiv"
    | `SHL -> "shl"
    | `SHR -> "shr"
    | `POW -> "pow"
    | `BV_CONCAT -> "bv_concat"
    | `STR_CONCAT -> "str_concat"
    | `BIC -> "bic")

let subprogram_type (st : AST.subprogram_type) : Yojson.Safe.t =
  unit_variant
    (match st with
    | ST_Procedure -> "procedure"
    | ST_Function -> "function"
    | ST_Getter -> "getter"
    | ST_Setter -> "setter")

(* The annotation wrapper. *)

(* The node inside an annotation, dropping the position the reference
   fills in and the type annotation the node does not carry. *)
let desc_of
    ({ desc; pos_start = _; pos_end = _; version = _; ty_opt = _ } :
      ('a, 'b) AST.t_annotated) : 'a =
  desc

(* The node and its inferred type. Only expressions and left-hand sides
   carry one, and only after type checking. *)
let typed_of
    ({ desc; ty_opt; pos_start = _; pos_end = _; version = _ } :
      ('a, AST.ty) AST.t_annotated) : 'a * AST.ty option =
  (desc, ty_opt)

(* Types. *)

let rec ty (t : AST.ty) : Yojson.Safe.t =
  match desc_of t with
  | T_Int kind -> variant "int" (constraint_kind kind)
  | T_Bits (width, fields) ->
      variant_n "bits" [ expr width; list bitfield fields ]
  | T_Real -> unit_variant "real"
  | T_String -> unit_variant "string"
  | T_Bool -> unit_variant "bool"
  | T_Enum labels -> variant "enum" (strings labels)
  | T_Tuple members -> variant "tuple" (list ty members)
  | T_Array (length, element) -> variant_n "array" [ expr length; ty element ]
  | T_Record fields -> variant "record" (list field fields)
  | T_Exception fields -> variant "exception" (list field fields)
  | T_Collection fields -> variant "collection" (list field fields)
  | T_Named name -> variant "named" (`String name)

and field (name, t) : Yojson.Safe.t = `List [ `String name; ty t ]

and constraint_kind (kind : AST.constraint_kind) : Yojson.Safe.t =
  match kind with
  | UnConstrained -> unit_variant "un_constrained"
  (* The second argument records where precision was lost, which is
     bookkeeping with no surface form. *)
  | WellConstrained (constraints, _) ->
      variant "well_constrained" (list int_constraint constraints)
  | PendingConstrained -> unit_variant "pending_constrained"
  | Parameterized name -> variant "parameterized" (`String name)

and int_constraint (c : AST.int_constraint) : Yojson.Safe.t =
  match c with
  | Constraint_Exact value -> variant "exact" (expr value)
  | Constraint_Range (lo, hi) -> variant_n "range" [ expr lo; expr hi ]

and bitfield (b : AST.bitfield) : Yojson.Safe.t =
  match b with
  | BitField_Simple (name, slices) ->
      variant_n "simple" [ `String name; list slice slices ]
  | BitField_Nested (name, slices, nested) ->
      variant_n "nested"
        [ `String name; list slice slices; list bitfield nested ]
  | BitField_Type (name, slices, t) ->
      variant_n "typed" [ `String name; list slice slices; ty t ]

(* Expressions. *)

(* A node and the type the typechecker inferred for it. The type is
   omitted rather than emitted as null when there is none, which is
   ordinary JSON and what serde reads for a field with a default. *)
and typed_node json inferred : Yojson.Safe.t =
  match inferred with
  | None -> record [ ("desc", json) ]
  | Some t -> record [ ("desc", json); ("ty", ty t) ]

and expr (e : AST.expr) : Yojson.Safe.t =
  let desc, inferred = typed_of e in
  typed_node (expr_desc desc) inferred

and expr_desc (e : AST.expr_desc) : Yojson.Safe.t =
  match e with
  | E_Literal value -> variant "literal" (literal value)
  | E_Var name -> variant "var" (`String name)
  | E_ATC (value, t) -> variant_n "atc" [ expr value; ty t ]
  | E_Binop (op, left, right) ->
      variant_n "binop" [ binop op; expr left; expr right ]
  | E_Unop (op, operand) -> variant_n "unop" [ unop op; expr operand ]
  | E_Call c -> variant "call" (call c)
  | E_Slice (base, slices) -> variant_n "slice" [ expr base; list slice slices ]
  | E_Cond (cond, then_, else_) ->
      variant_n "cond" [ expr cond; expr then_; expr else_ ]
  | E_GetArray (base, index) -> variant_n "get_array" [ expr base; expr index ]
  | E_GetField (base, name) -> variant_n "get_field" [ expr base; `String name ]
  | E_GetFields (base, names) ->
      variant_n "get_fields" [ expr base; strings names ]
  | E_GetCollectionFields (base, names) ->
      variant_n "get_collection_fields" [ `String base; strings names ]
  | E_GetItem (base, index) -> variant_n "get_item" [ expr base; `Int index ]
  | E_Record (t, fields) ->
      variant_n "record" [ ty t; list (pair string expr) fields ]
  | E_Tuple items -> variant "tuple" (list expr items)
  | E_Array { length; value } ->
      variant "array" (record [ ("length", expr length); ("value", expr value) ])
  | E_Arbitrary t -> variant "arbitrary" (ty t)
  | E_Pattern (base, matcher) ->
      variant_n "pattern" [ expr base; pattern_matcher matcher ]

and call ({ name; params; args; call_type } : AST.call) : Yojson.Safe.t =
  record
    [
      ("name", `String name);
      ("params", list expr params);
      ("args", list expr args);
      ("call_type", subprogram_type call_type);
    ]

and slice (s : AST.slice) : Yojson.Safe.t =
  match s with
  | Slice_Single index -> variant "single" (expr index)
  | Slice_Range (hi, lo) -> variant_n "range" [ expr hi; expr lo ]
  | Slice_Length (start, length) ->
      variant_n "length" [ expr start; expr length ]
  | Slice_Star (factor, length) -> variant_n "star" [ expr factor; expr length ]

(* Patterns. *)

and pattern_matcher ((patterns, sign) : AST.pattern list * AST.pattern_kind) :
    Yojson.Safe.t =
  record
    [
      ("patterns", list pattern patterns);
      ( "sign",
        unit_variant
          (match sign with Positive -> "positive" | Negative -> "negative") );
    ]

and pattern (p : AST.pattern) : Yojson.Safe.t =
  match desc_of p with
  | Pattern_All -> unit_variant "all"
  | Pattern_Geq bound -> variant "geq" (expr bound)
  | Pattern_Leq bound -> variant "leq" (expr bound)
  | Pattern_Mask mask ->
      variant "mask"
        (`String (mask_bits (Bitvector.mask_to_canonical_string mask)))
  | Pattern_Range (lo, hi) -> variant_n "range" [ expr lo; expr hi ]
  | Pattern_Single value -> variant "single" (expr value)

(* Left-hand sides. *)

and lexpr (le : AST.lexpr) : Yojson.Safe.t =
  let desc, inferred = typed_of le in
  typed_node (lexpr_desc desc) inferred

and lexpr_desc (le : AST.lexpr_desc) : Yojson.Safe.t =
  match le with
  | LE_Discard -> unit_variant "discard"
  | LE_Var name -> variant "var" (`String name)
  | LE_Slice (base, slices) ->
      variant_n "slice" [ lexpr base; list slice slices ]
  | LE_SetArray (base, index) -> variant_n "set_array" [ lexpr base; expr index ]
  | LE_SetField (base, name) -> variant_n "set_field" [ lexpr base; `String name ]
  | LE_SetFields (base, names, ranges) ->
      variant_n "set_fields" [ lexpr base; strings names; list int_pair ranges ]
  | LE_SetCollectionFields (base, names, ranges) ->
      variant_n "set_collection_fields"
        [ `String base; strings names; list int_pair ranges ]
  | LE_Destructuring parts -> variant "destructuring" (list lexpr parts)

and int_pair (a, b) : Yojson.Safe.t = `List [ `Int a; `Int b ]

(* Statements. *)

and stmt (s : AST.stmt) : Yojson.Safe.t =
  match desc_of s with
  | S_Pass -> unit_variant "pass"
  | S_Seq (first, second) -> variant_n "seq" [ stmt first; stmt second ]
  | S_Decl (keyword, item, declared, value) ->
      variant_n "decl"
        [
          local_decl_keyword keyword;
          local_decl_item item;
          option ty declared;
          option expr value;
        ]
  | S_Assign (target, value) -> variant_n "assign" [ lexpr target; expr value ]
  | S_Call c -> variant "call" (call c)
  | S_Return value -> variant "return" (option expr value)
  | S_Cond (cond, then_, else_) ->
      variant_n "cond" [ expr cond; stmt then_; stmt else_ ]
  | S_Assert value -> variant "assert" (expr value)
  | S_For { index_name; start_e; dir; end_e; body; limit } ->
      variant "for"
        (record
           [
             ("index_name", `String index_name);
             ("start", expr start_e);
             ("dir", unit_variant (match dir with Up -> "up" | Down -> "down"));
             ("end", expr end_e);
             ("body", stmt body);
             ("limit", option expr limit);
           ])
  | S_While (cond, limit, body) ->
      variant_n "while" [ expr cond; option expr limit; stmt body ]
  | S_Repeat (body, cond, limit) ->
      variant_n "repeat" [ stmt body; expr cond; option expr limit ]
  | S_Throw (value, thrown) -> variant_n "throw" [ expr value; option ty thrown ]
  | S_Try (body, catchers, otherwise) ->
      variant_n "try" [ stmt body; list catcher catchers; option stmt otherwise ]
  | S_Print { args; newline; debug } ->
      variant "print"
        (record
           [
             ("args", list expr args);
             ("newline", `Bool newline);
             ("debug", `Bool debug);
           ])
  | S_Unreachable -> unit_variant "unreachable"
  | S_Pragma (name, args) -> variant_n "pragma" [ `String name; list expr args ]

and catcher (name, caught, handler) : Yojson.Safe.t =
  `List [ option string name; ty caught; stmt handler ]

and local_decl_keyword (k : AST.local_decl_keyword) : Yojson.Safe.t =
  unit_variant (match k with LDK_Var -> "var" | LDK_Let -> "let")

and local_decl_item (item : AST.local_decl_item) : Yojson.Safe.t =
  match item with
  | LDI_Var name -> variant "var" (`String name)
  | LDI_Tuple names -> variant "tuple" (strings names)

(* Declarations. *)

let func_qualifier (q : AST.func_qualifier) : Yojson.Safe.t =
  unit_variant
    (match q with
    | Pure -> "pure"
    | Readonly -> "readonly"
    | Noreturn -> "noreturn")

let override_info (o : AST.override_info) : Yojson.Safe.t =
  unit_variant
    (match o with Impdef -> "impdef" | Implementation -> "implementation")

let subprogram_body (body : AST.subprogram_body) : Yojson.Safe.t =
  match body with
  | SB_ASL body -> variant "asl" (stmt body)
  | SB_Primitive side_effecting ->
      variant "primitive" (record [ ("side_effecting", `Bool side_effecting) ])

(* The builtin flag is typechecker bookkeeping for parameter handling at
   call sites, with no bearing on semantics, so it is dropped. *)
let func
    ({
       name;
       parameters;
       args;
       body;
       return_type;
       subprogram_type = st;
       recurse_limit;
       qualifier;
       override;
       builtin = _;
     } :
      AST.func) : Yojson.Safe.t =
  record
    [
      ("name", `String name);
      ("parameters", list (pair string (option ty)) parameters);
      ("args", list (pair string ty) args);
      ("body", subprogram_body body);
      ("return_type", option ty return_type);
      ("subprogram_type", subprogram_type st);
      ("recurse_limit", option expr recurse_limit);
      ("qualifier", option func_qualifier qualifier);
      ("override_info", option override_info override);
    ]

let global_decl_keyword (k : AST.global_decl_keyword) : Yojson.Safe.t =
  unit_variant
    (match k with
    | GDK_Constant -> "constant"
    | GDK_Config -> "config"
    | GDK_Let -> "let"
    | GDK_Var -> "var")

let global_decl
    ({ keyword; name; ty = declared; initial_value } : AST.global_decl) :
    Yojson.Safe.t =
  record
    [
      ("keyword", global_decl_keyword keyword);
      ("name", `String name);
      ("ty", option ty declared);
      ("initial_value", option expr initial_value);
    ]

let decl (d : AST.decl) : Yojson.Safe.t =
  match desc_of d with
  | D_Func f -> variant "func" (func f)
  | D_GlobalStorage g -> variant "global_storage" (global_decl g)
  | D_TypeDecl (name, t) -> variant_n "type_decl" [ `String name; ty t ]
  | D_Pragma (name, args) -> variant_n "pragma" [ `String name; list expr args ]

(* The static environment. *)

(* Only the two maps the pipeline consumes are carried; the rest are
   recoverable from the tree or are bookkeeping. Global storage types are
   on the declarations themselves, since print_typed fills them in;
   declared types repeat the type declarations apart from a time frame;
   expression equivalences are a normalization detail. The subprogram
   table is a second copy of every body, and the one thing in it that the
   tree lacks is the side-effect set inferred per subprogram, which wants
   exporting as a summary keyed by name when something needs it. *)
let environment
    ({
       declared_types = _;
       constant_values;
       storage_types = _;
       subprograms = _;
       overloaded_subprograms;
       expr_equiv = _;
     } :
      StaticEnv.global) : Yojson.Safe.t =
  let entries map f =
    ASTUtils.IMap.fold (fun k v acc -> (k, f v) :: acc) map []
  in
  record
    [
      ( "constants",
        `List
          (List.rev_map
             (fun (name, value) -> `List [ `String name; literal value ])
             (entries constant_values (fun v -> v))) );
      ( "overloads",
        `List
          (List.rev_map
             (fun (name, names) -> `List [ `String name; strings names ])
             (entries overloaded_subprograms ASTUtils.ISet.elements)) );
    ]

(* Writing. *)

(* One JSON value per line: the environment, then each declaration, so both
   sides stream rather than holding the architecture in memory. Compact
   rather than pretty-printed, because the generated register accessors
   chain tens of thousands of conditionals deep and indentation alone would
   be quadratic in that depth. *)
let write channel env ast =
  let buffer = Buffer.create (1 lsl 16) in
  let emit json =
    Buffer.clear buffer;
    Yojson.Safe.to_buffer buffer json;
    Buffer.add_char buffer '\n';
    Buffer.output_buffer channel buffer
  in
  emit (environment env);
  (* The builder accumulates declarations in reverse; emit them the way they
     were written, so an accessor's getter precedes its setter and a reader
     can pair them without knowing the quirk. *)
  List.iter (fun d -> emit (decl d)) (List.rev ast)
