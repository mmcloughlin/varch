//! Assembly printing for each instruction.

/// Define the `printer` module from the syntax tables.
///
/// A target with an assembly syntax invokes this beside `assembler!`.
/// Architecture-specific operands provide their own assembly
/// representation by implementing `ToSymbol`.
#[macro_export]
macro_rules! printer {
    () => {
        /// The assembly representation of each instruction.
        pub mod printer {
            use ::core::fmt;

            use crate::generated::types;

            /// An operand the target converts to its assembly representation.
            pub(crate) trait ToSymbol {
                type Symbol: fmt::Display + fmt::Debug;

                /// The operand's assembly representation, or `None` where it
                /// has none.
                fn to_symbol(&self) -> Option<Self::Symbol>;
            }

            /// A number's assembly representation, such as a register's.
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub(crate) enum NumberSymbol {
                /// By name.
                Name(&'static str),
                /// By a prefix and the number, as `x3` or `#24`.
                Number { prefix: &'static str, number: u32 },
            }

            impl fmt::Display for NumberSymbol {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    match self {
                        NumberSymbol::Name(name) => f.write_str(name),
                        NumberSymbol::Number { prefix, number } => write!(f, "{prefix}{number}"),
                    }
                }
            }

            crate::generated::syntax::for_each_register_file!($crate::register_file_impl);
            crate::generated::syntax::for_each_syntax!($crate::printer_impl);
        }
    };
}

/// Define how each register file represents a register in assembly.
#[doc(hidden)]
#[macro_export]
macro_rules! register_file_impl {
    (
        $(
            $file:ident $ty:ident $index:ident $prefix:literal {
                $( $number:literal => $name:literal, )*
            }
        )*
    ) => {
        $(
            fn $file(register: &types::$ty) -> NumberSymbol {
                $crate::number_symbol!(register.$index.value(), $prefix { $( $number => $name, )* })
            }
        )*
    };
}

/// The assembly representation of the number `value`, such as `xzr` or
/// `x3`.
#[doc(hidden)]
#[macro_export]
macro_rules! number_symbol {
    ($value:expr, $prefix:literal { $( $number:literal => $name:literal, )* }) => {
        match u32::from($value) {
            $( $number => NumberSymbol::Name($name), )*
            number => NumberSymbol::Number { prefix: $prefix, number },
        }
    };
}

/// Define the assembly representation of each row of the syntax table.
#[doc(hidden)]
#[macro_export]
macro_rules! printer_impl {
    (
        $(
            $ir:ident $symbols:ident [ $( $term:tt )* ] { $( $field:ident : $kind:tt, )* }
        )+
    ) => {
        $(
            #[doc = concat!(
                "The assembly representation of a [`",
                stringify!($ir),
                "`](types::",
                stringify!($ir),
                ").",
            )]
            #[derive(Debug)]
            pub struct $symbols {
                $( $field: $crate::symbol_type!($kind), )*
            }

            impl types::$ir {
                /// The instruction's assembly representation, or `None`
                /// where it has none.
                pub fn symbols(&self) -> Option<$symbols> {
                    Some($symbols {
                        $( $field: $crate::symbol_value!(self, $field, $kind), )*
                    })
                }
            }

            impl fmt::Display for $symbols {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    $( $crate::display_term!(self, f, $term); )*
                    Ok(())
                }
            }
        )+

        /// An instruction's assembly representation.
        #[derive(Debug)]
        pub enum Symbols {
            $(
                #[doc = concat!(
                    "The assembly representation of a [`",
                    stringify!($ir),
                    "`](types::",
                    stringify!($ir),
                    ").",
                )]
                $ir($symbols),
            )+
        }

        impl crate::Inst {
            /// The instruction's assembly representation, or `None` where
            /// it has none.
            pub fn symbols(&self) -> Option<Symbols> {
                match self {
                    $( Self::$ir(inst) => inst.symbols().map(Symbols::$ir), )+
                }
            }
        }

        impl fmt::Display for Symbols {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $( Self::$ir(symbols) => fmt::Display::fmt(symbols, f), )+
                }
            }
        }
    };
}

/// The type of a placeholder's assembly representation.
#[doc(hidden)]
#[macro_export]
macro_rules! symbol_type {
    ((register $( $rest:tt )*)) => {
        NumberSymbol
    };
    ((table $( $rest:tt )*)) => {
        &'static str
    };
    ((number $( $rest:tt )*)) => {
        NumberSymbol
    };
    ((value)) => {
        i64
    };
    ((symbol $ty:ident)) => {
        <types::$ty as ToSymbol>::Symbol
    };
}

/// The assembly representation an instruction's field converts to.
#[doc(hidden)]
#[macro_export]
macro_rules! symbol_value {
    ($inst:ident, $field:ident, (register $file:ident)) => {
        $file(&$inst.$field)
    };
    (
        $inst:ident, $field:ident,
        (register by $key:ident $ty:ident { $( $variant:ident => $file:ident, )* })
    ) => {
        match $inst.$key {
            $( types::$ty::$variant => $file(&$inst.$field), )*
        }
    };
    (
        $inst:ident, $field:ident,
        (table $ty:ident { $( $variant:ident => $text:literal, )* })
    ) => {
        match $inst.$field {
            $( types::$ty::$variant => $text, )*
        }
    };
    (
        $inst:ident, $field:ident,
        (number $prefix:literal { $( $number:literal => $name:literal, )* })
    ) => {
        $crate::number_symbol!($inst.$field.value(), $prefix { $( $number => $name, )* })
    };
    ($inst:ident, $field:ident, (value)) => {
        i64::from($inst.$field.value())
    };
    ($inst:ident, $field:ident, (symbol $ty:ident)) => {
        ToSymbol::to_symbol(&$inst.$field)?
    };
}

/// Display one term of an instruction's assembly.
#[doc(hidden)]
#[macro_export]
macro_rules! display_term {
    ($symbols:ident, $f:ident, $text:literal) => {
        $f.write_str($text)?
    };
    ($symbols:ident, $f:ident, $field:ident) => {
        fmt::Display::fmt(&$symbols.$field, $f)?
    };
}
