// Abstract Syntax Tree Definitions
#![allow(dead_code)]


#[derive(Debug, Clone)]
pub struct Program {
    pub functions: Vec<Function>,
    pub structs: Vec<StructDecl>,
    pub enums: Vec<EnumDecl>,
    pub globals: Vec<Statement>,
    pub namespaces: Vec<NamespaceDecl>,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: String,
    pub fields: Vec<FuncArg>, // Reusing FuncArg (name: Type) as StructField
}

#[derive(Debug, Clone)]
pub struct NamespaceDecl {
    pub name: String,
    pub functions: Vec<Function>,
    pub structs: Vec<StructDecl>,
    pub enums: Vec<EnumDecl>,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub variants: Vec<Variant>,
}

#[derive(Debug, Clone)]
pub struct Variant {
    pub name: String,
    pub types: Vec<Type>, // Data types for the variant
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub args: Vec<FuncArg>,
    pub return_type: Type,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct FuncArg {
    pub name: String,
    pub typ: Type,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub statements: Vec<Statement>,
}

#[derive(Debug, Clone)]
pub enum Statement {
    VarDecl {
        name: String,
        typ: Type, // Optional in future inference, explicit for now
        value: Expression,
    },
    Assignment {
        name: String,
        value: Expression,
    },
    ArrayAssignment {
        array: String,
        index: Expression,
        value: Expression,
    },
    MemberAssignment {
        object: String,
        member: String,
        value: Expression,
    },
    ExpressionStmt(Expression),
    Return(Expression),
    If {
        condition: Expression,
        then_branch: Block,
        else_branch: Option<Block>, // NoChet
    },
    While {
        condition: Expression,
        body: Block,
    },
    RangeLoop {
        variable: String,
        start: Expression,
        end: Expression,
        body: Block,
    },
    Match {
        target: Expression,
        arms: Vec<MatchArm>,
    },
    Block(Block),
    SahaBlock {
        statements: Vec<Statement>,
    },
    Break, // Viram
    Continue, // Anuvart
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pattern: MatchPattern,
    pub body: Statement, // Simplified: one statement per arm or a block
}

#[derive(Debug, Clone)]
pub enum MatchPattern {
    Literal(Expression),
    Underscore,
    Variant {
        enum_name: Option<String>,
        variant_name: String,
        bindings: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub enum Expression {
    Number(i64),
    Float(f64),
    StringLit(String),
    Identifier(String),
    BinaryOp {
        left: Box<Expression>,
        op: BinaryOperator,
        right: Box<Expression>,
    },
    FunctionCall {
        name: String,
        args: Vec<Expression>,
    },
    StructInit {
        name: String,
        fields: Vec<Expression>,
    },
    MemberAccess {
        object: Box<Expression>,
        member: String,
    },
    EnumVariant {
        enum_name: String,
        variant_name: String,
        args: Vec<Expression>,
    },
    ArrayInit(Vec<Expression>),
    ArrayIndex {
        array: Box<Expression>,
        index: Box<Expression>,
    },
    Read, // पठ()
    Dosha, // global_error check
    Await(Box<Expression>), // Pratiksha expression
    Suffixed {
        expr: Box<Expression>,
        vibhakti: VibhaktiCase,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum VibhaktiCase {
    Nominative, // Prathama
    Accusative, // Dvitiya (-m)
    Instrumental, // Tritiya (-ena)
    Dative, // Chaturthi (-aya)
    Ablative, // Panchami (-at)
    Genitive, // Shashti (-asya)
    Locative, // Saptami (-su)
}

#[derive(Debug, Clone)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Equals,
    GreaterThan,
    LessThan,
    DoubleEquals,
    NotEquals,
    LessThanEquals,
    GreaterThanEquals,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Int,    // Sankhya / Ank
    Float,  // Dashansh
    String, // Sutra
    Void,   // Shunya
    Custom(String),
    Array(Box<Type>, usize),
    Reference(Box<Type>), // Sambandha (Pass by Reference)
    Infer, // For type inference
}
