/*!
 * MIR Core Types — shared type and operator shapes.
 *
 * This crate keeps the pure, low-dependency MIR value/type surface separate
 * from the larger `src/mir` workspace so future crate seams can be split
 * mechanically.
 */

use std::fmt;

/// Constant values in MIR
#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    Integer(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Null,
    Void,
}

impl fmt::Display for ConstValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConstValue::Integer(n) => write!(f, "{}", n),
            ConstValue::Float(fl) => write!(f, "{}", fl),
            ConstValue::Bool(b) => write!(f, "{}", b),
            ConstValue::String(s) => write!(f, "\"{}\"", s),
            ConstValue::Null => write!(f, "null"),
            ConstValue::Void => write!(f, "void"),
        }
    }
}

/// Binary operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    // Arithmetic
    Add,
    Sub,
    Mul,
    Div,
    Mod,

    // Bitwise
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,

    // Logical
    And,
    Or,
}

// Keep the public glyph and accepted legacy word for each operator together.
macro_rules! binary_wire_symbols {
    ($($op:ident => $glyph:literal $(| $alias:literal)?),+;
     $($logical:ident => $projection:ident | $word:literal),+ $(,)?) => {
        impl BinaryOp {
            pub const fn wire_symbol(self) -> &'static str {
                match self {
                    $(Self::$op => $glyph,)+
                    $(Self::$logical => Self::$projection.wire_symbol(),)+
                }
            }

            pub fn from_wire_symbol(symbol: &str) -> Option<Self> {
                match symbol {
                    $($glyph => Some(Self::$op),)+
                    _ => None,
                }
            }

            pub fn from_legacy_wire_word(word: &str) -> Option<Self> {
                match word {
                    $($($alias => Some(Self::$op),)?)+
                    $($word => Some(Self::$logical),)+
                    _ => None,
                }
            }
        }
    };
}

binary_wire_symbols! {
    Add => "+",
    Sub => "-",
    Mul => "*",
    Div => "/",
    Mod => "%",
    BitAnd => "&" | "bitand",
    BitOr => "|" | "bitor",
    BitXor => "^" | "bitxor",
    Shl => "<<" | "shl",
    Shr => ">>" | "shr";
    // The published glyphs predate distinct logical operator identities.
    And => BitAnd | "and",
    Or => BitOr | "or",
}

/// Unary operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    // Arithmetic
    Neg,

    // Logical
    Not,

    // Bitwise
    BitNot,
}

/// Comparison operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Eq,
    Ne,
    /// Equality of one borrowed Dynamic and one exact scalar. Lowering
    /// preserves the language predicate and the separate operand contract.
    DynamicScalarEquality {
        negated: bool,
        dynamic_left: bool,
    },
    Lt,
    Le,
    Gt,
    Ge,
}

macro_rules! compare_wire_symbols {
    ($($op:ident => $glyph:literal),+ $(,)?) => {
        impl CompareOp {
            pub const fn wire_symbol(self) -> &'static str {
                match self {
                    $(Self::$op => $glyph,)+
                    Self::DynamicScalarEquality { negated, .. } => {
                        if negated { Self::Ne } else { Self::Eq }.wire_symbol()
                    }
                }
            }

            pub fn from_wire_symbol(symbol: &str) -> Option<Self> {
                match symbol {
                    $($glyph => Some(Self::$op),)+
                    _ => None,
                }
            }

            pub fn from_legacy_wire_name(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($op) => Some(Self::$op),)+
                    _ => None,
                }
            }
        }
    };
}

compare_wire_symbols! {
    Eq => "==",
    Ne => "!=",
    Lt => "<",
    Le => "<=",
    Gt => ">",
    Ge => ">=",
}

impl CompareOp {
    /// A borrow observation must run while the original carrier is live.
    pub const fn reads_dynamic(self) -> bool {
        matches!(self, Self::DynamicScalarEquality { .. })
    }
}

/// MIR type system
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MirType {
    Integer,
    Float,
    Bool,
    String,
    /// Internal by-value tagged Static/Owned Text operand used by typed
    /// source Loop PHIs. This is not a language String or an owned Home.
    TextOperand,
    /// Opaque token for one source Dynamic call result. This is distinct
    /// from both tagged Dynamic input and any language-level scalar/handle.
    DynamicCarrier,
    Box(String), // Box type with name
    Array(Box<MirType>),
    Future(Box<MirType>), // Future containing a type
    WeakRef,              // Phase 285A1: Weak reference type
    Void,
    Unknown,
}

/// Kind of unified type operation (PoC)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeOpKind {
    Check,
    Cast,
}

/// Kind of unified weak reference operation (PoC)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeakRefOp {
    New,
    Load,
}

/// Kind of unified barrier operation (PoC)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierOp {
    Read,
    Write,
}
