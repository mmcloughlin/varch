//! Generated types for the AARCHMRS machine-readable data schema.
//!
//! Do not edit by hand; regenerate via `cargo run -p mrsschema`.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArrayAccessOp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub var: BinaryOpExpression,
    pub index: BinaryOpExpression,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub var: AssignmentVar,
    pub val: BinaryOpExpression,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum AssignmentVar {
    #[serde(rename = "AST.SquareOp")]
    SquareOp(Box<SquareOp>),
    #[serde(rename = "AST.ArrayAccessOp")]
    ArrayAccessOp(Box<ArrayAccessOp>),
    #[serde(rename = "AST.DotAtom")]
    DotAtom(Box<DotAtom>),
    #[serde(rename = "AST.Identifier")]
    Identifier(Box<Identifier>),
    #[serde(rename = "AST.Concat")]
    Concat(Box<Concat>),
    #[serde(rename = "AST.Tuple")]
    Tuple(Box<Tuple>),
    #[serde(rename = "AST.Function")]
    Function(Box<Function>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum BinaryOp {
    BinaryOpVariant0(Box<BinaryOpVariant0>),
    BinaryOpVariant1(Box<BinaryOpVariant1>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum BinaryOpExpression {
    TypesString(Box<TypesString>),
    TypesField(Box<TypesField>),
    TypesPstateField(Box<TypesPstateField>),
    TypesRegisterType(Box<TypesRegisterType>),
    TypesRegisterMultiFields(Box<TypesRegisterMultiFields>),
    Value(Box<Value>),
    Bool(Box<Bool>),
    Real(Box<Real>),
    Integer(Box<Integer>),
    Set(Box<Set>),
    Function(Box<Function>),
    SquareOp(Box<SquareOp>),
    ArrayAccessOp(Box<ArrayAccessOp>),
    Concat(Box<Concat>),
    Tuple(Box<Tuple>),
    DotAtom(Box<DotAtom>),
    Identifier(Box<Identifier>),
    TypeAnnotation(Box<TypeAnnotation>),
    UnaryOp(Box<UnaryOp>),
    BinaryOp(Box<BinaryOp>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BinaryOpVariant0 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub left: BinaryOpExpression,
    pub op: String,
    pub right: BinaryOpExpression,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BinaryOpVariant1 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub left: BinaryOpExpression,
    pub op: String,
    pub right: BinaryOpExpression,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bool {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Concat {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub values: Vec<BinaryOpExpression>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Description {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Text>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DotAtom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub values: Vec<BinaryOpExpression>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExpressionRange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub expression: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ForLoop {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub variable: Identifier,
    pub start: BinaryOpExpression,
    pub ascending: bool,
    pub end: BinaryOpExpression,
    pub statements: StatementBlock,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Function {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub name: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Vec<BinaryOpExpression>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Vec<BinaryOpExpression>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Identifier {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: IdentifierRegex,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct IdentifierCIdentifierRegex(pub String);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct IdentifierRegex(pub String);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IfBlock {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub condition: TraitsHasConditionCondition,
    pub if_clause: StatementBlock,
    #[serde(default)]
    pub else_clause: Option<StatementBlock>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionAssembly {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Description>,
    pub symbols: Vec<InstructionAssemblySymbolsItem>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum InstructionAssemblySymbolsItem {
    #[serde(rename = "Instruction.Symbols.Literal")]
    Literal(Box<InstructionSymbolsLiteral>),
    #[serde(rename = "Instruction.Symbols.RuleReference")]
    RuleReference(Box<InstructionSymbolsRuleReference>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionEncodesetBits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<InstructionEncodesetFieldAbstractMeta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: Value,
    pub range: InstructionEncodesetFieldAbstractRange,
    pub should_be_mask: InstructionEncodesetFieldAbstractShouldBeMask,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionEncodesetEncodeset {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub values: Vec<InstructionEncodesetEncodesetValuesItem>,
    pub width: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum InstructionEncodesetEncodesetValuesItem {
    #[serde(rename = "Instruction.Encodeset.Bits")]
    Bits(Box<InstructionEncodesetBits>),
    #[serde(rename = "Instruction.Encodeset.Field")]
    Field(Box<InstructionEncodesetField>),
    #[serde(rename = "Instruction.Encodeset.ShouldBeBits")]
    ShouldBeBits(Box<InstructionEncodesetShouldBeBits>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionEncodesetField {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<InstructionEncodesetFieldAbstractMeta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub name: IdentifierCIdentifierRegex,
    pub range: InstructionEncodesetFieldAbstractRange,
    pub value: InstructionEncodesetFieldAbstractValue,
    pub should_be_mask: InstructionEncodesetFieldAbstractShouldBeMask,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct InstructionEncodesetFieldAbstractMeta(pub Meta);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct InstructionEncodesetFieldAbstractRange(pub Range);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct InstructionEncodesetFieldAbstractShouldBeMask(pub Value);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct InstructionEncodesetFieldAbstractValue(pub Value);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionEncodesetShouldBeBits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<InstructionEncodesetFieldAbstractMeta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: Value,
    pub range: InstructionEncodesetFieldAbstractRange,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub should_be_mask: Option<InstructionEncodesetFieldAbstractShouldBeMask>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionInstruction {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub name: IdentifierCIdentifierRegex,
    pub encoding: InstructionEncodesetEncodeset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<InstructionAssembly>,
    #[serde(default)]
    pub assemble: Option<StatementBlock>,
    #[serde(default)]
    pub disassemble: Option<StatementBlock>,
    #[serde(default)]
    pub assertions: Option<TraitsHasConstraintsConstraints>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub properties: Option<IndexMap<String, serde_json::Value>>,
    #[serde(default)]
    pub preferred: Option<TraitsHasConditionCondition>,
    pub operation_id: IdentifierCIdentifierRegex,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operational_note: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decode: Option<Text>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<InstructionInstructionChildrenItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<TraitsHasConditionCondition>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionInstructionAlias {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub name: IdentifierCIdentifierRegex,
    pub operation_id: IdentifierCIdentifierRegex,
    pub assembly: InstructionAssembly,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred: Option<TraitsHasConditionCondition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<TraitsHasConditionCondition>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum InstructionInstructionChildrenItem {
    #[serde(rename = "Instruction.Instruction")]
    Instruction(Box<InstructionInstruction>),
    #[serde(rename = "Instruction.InstructionInstance")]
    InstructionInstance(Box<InstructionInstructionInstance>),
    #[serde(rename = "Instruction.InstructionAlias")]
    InstructionAlias(Box<InstructionInstructionAlias>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionInstructionGroup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub name: IdentifierCIdentifierRegex,
    #[serde(default)]
    pub title: Option<String>,
    pub encoding: InstructionEncodesetEncodeset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<TraitsHasConditionCondition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<InstructionInstructionGroupChildrenItem>>,
    #[serde(default)]
    pub operation_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum InstructionInstructionGroupChildrenItem {
    #[serde(rename = "Instruction.InstructionGroup")]
    InstructionGroup(Box<InstructionInstructionGroup>),
    #[serde(rename = "Instruction.Instruction")]
    Instruction(Box<InstructionInstruction>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionInstructionInstance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub name: IdentifierCIdentifierRegex,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub properties: Option<IndexMap<String, serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<TraitsHasConditionCondition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<InstructionInstructionInstance>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionInstructionSet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub name: IdentifierCIdentifierRegex,
    pub encoding: InstructionEncodesetEncodeset,
    pub read_width: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<TraitsHasConditionCondition>,
    #[serde(default)]
    pub operation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<InstructionInstructionSetChildrenItem>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum InstructionInstructionSetChildrenItem {
    #[serde(rename = "Instruction.InstructionGroup")]
    InstructionGroup(Box<InstructionInstructionGroup>),
    #[serde(rename = "Instruction.Instruction")]
    Instruction(Box<InstructionInstruction>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionInstructions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly_rules: Option<IndexMap<String, InstructionInstructionsAssemblyRulesValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<Vec<InstructionInstructionSet>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operations: Option<IndexMap<String, InstructionInstructionsOperationsValue>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum InstructionInstructionsAssemblyRulesValue {
    #[serde(rename = "Instruction.Rules.Choice")]
    Choice(Box<InstructionRulesChoice>),
    #[serde(rename = "Instruction.Rules.Rule")]
    Rule(Box<InstructionRulesRule>),
    #[serde(rename = "Instruction.Rules.Token")]
    Token(Box<InstructionRulesToken>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum InstructionInstructionsOperationsValue {
    #[serde(rename = "Instruction.Operation")]
    Operation(Box<InstructionOperation>),
    #[serde(rename = "Instruction.OperationAlias")]
    OperationAlias(Box<InstructionOperationAlias>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionOperation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub operation: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decode: Option<Text>,
    pub description: InstructionOperationAbstractDescription,
    pub brief: InstructionOperationAbstractBrief,
    pub title: InstructionOperationAbstractTitle,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct InstructionOperationAbstractBrief(pub String);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct InstructionOperationAbstractDescription(pub Text);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct InstructionOperationAbstractTitle(pub String);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionOperationAlias {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub operation_id: IdentifierCIdentifierRegex,
    pub description: InstructionOperationAbstractDescription,
    pub brief: InstructionOperationAbstractBrief,
    pub title: InstructionOperationAbstractTitle,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionRulesChoice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub choices: Vec<Option<InstructionAssembly>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Description>,
    #[serde(default)]
    pub display: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionRulesRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    #[serde(default)]
    pub assemble: Option<StatementBlock>,
    #[serde(default)]
    pub disassemble: Option<StatementBlock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Description>,
    pub symbols: Option<InstructionAssembly>,
    #[serde(default)]
    pub display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<TraitsHasConditionCondition>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionRulesToken {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    #[serde(default)]
    pub default: Option<String>,
    pub pattern: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionSymbolsLiteral {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionSymbolsRuleReference {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub rule_id: IdentifierCIdentifierRegex,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Integer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Meta(pub serde_json::Value);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub start: i64,
    pub width: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Rangeset(pub Vec<RangesetItem>);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum RangesetItem {
    #[serde(rename = "Range")]
    Range(Box<Range>),
    #[serde(rename = "ExpressionRange")]
    ExpressionRange(Box<ExpressionRange>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Real {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Return {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub val: Option<BinaryOpExpression>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Set {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<BinaryOpExpression>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Slice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub left: BinaryOpExpression,
    pub right: BinaryOpExpression,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SquareOp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub var: BinaryOpExpression,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Vec<SquareOpArgumentsItem>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum SquareOpArgumentsItem {
    BinaryOpExpression(Box<BinaryOpExpression>),
    Slice(Box<Slice>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatementBlock {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statements: Option<Vec<StatementBlockStatementsItem>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum StatementBlockStatementsItem {
    #[serde(rename = "AST.StatementBlock")]
    StatementBlock(Box<StatementBlock>),
    #[serde(rename = "AST.Assignment")]
    Assignment(Box<Assignment>),
    #[serde(rename = "AST.Return")]
    Return(Box<Return>),
    #[serde(rename = "AST.Function")]
    Function(Box<Function>),
    #[serde(rename = "AST.If")]
    If(Box<IfBlock>),
    #[serde(rename = "AST.ForLoop")]
    ForLoop(Box<ForLoop>),
    #[serde(rename = "AST.VariableDeclaration")]
    VariableDeclaration(Box<VariableDeclaration>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Text(pub Option<TextInner>);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum TextInner {
    TextInnerVariant0ItemArray(Vec<TextInnerVariant0Item>),
    String(String),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum TextInnerVariant0Item {
    StringArray(Vec<String>),
    String(String),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct TraitsHasConditionCondition(pub BinaryOpExpression);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct TraitsHasConstraintsConstraints(pub Vec<BinaryOpExpression>);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tuple {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub values: Vec<BinaryOpExpression>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Type {
    TypeVariant0(Box<TypeVariant0>),
    String(String),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum TypeAnnotation {
    TypeAnnotationVariant0(Box<TypeAnnotationVariant0>),
    String(String),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypeAnnotationVariant0 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub var: TypeAnnotationVariant0Var,
    #[serde(rename = "type")]
    pub type_: Type,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum TypeAnnotationVariant0Var {
    #[serde(rename = "AST.Identifier")]
    Identifier(Box<Identifier>),
    #[serde(rename = "AST.DotAtom")]
    DotAtom(Box<DotAtom>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypeVariant0 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub name: TypeVariant0Name,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "_type")]
pub enum TypeVariant0Name {
    #[serde(rename = "AST.Identifier")]
    Identifier(Box<Identifier>),
    #[serde(rename = "AST.Function")]
    Function(Box<Function>),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesField {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: TypesFieldValue,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesFieldValue {
    pub state: TypesRegisterTypeState,
    pub name: TypesRegisterTypeName,
    pub field: String,
    #[serde(default)]
    pub slices: Option<Rangeset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<TypesRegisterTypeInstance>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesPstateField {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: TypesPstateFieldValue,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesPstateFieldValue {
    pub name: String,
    #[serde(default)]
    pub slices: Option<Rangeset>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesRegisterMultiFields {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: TypesRegisterMultiFieldsValue,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesRegisterMultiFieldsValue {
    pub fields: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub register: Option<TypesRegisterTypeName>,
    pub name: TypesRegisterTypeName,
    pub state: TypesRegisterTypeState,
    #[serde(default)]
    pub slices: Option<Rangeset>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesRegisterType {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: TypesRegisterTypeValue,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct TypesRegisterTypeInstance(pub Option<String>);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct TypesRegisterTypeName(pub String);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct TypesRegisterTypeState(pub String);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesRegisterTypeValue {
    pub name: TypesRegisterTypeName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<TypesRegisterTypeInstance>,
    pub state: TypesRegisterTypeState,
    #[serde(default)]
    pub slices: Option<Rangeset>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypesString {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnaryOp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub op: String,
    pub expr: BinaryOpExpression,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Value {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meaning: Option<Text>,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VariableDeclaration {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _meta: Option<Meta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub _type: Option<String>,
    pub var: Identifier,
    pub val: BinaryOpExpression,
}
