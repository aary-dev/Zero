use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    I64,
    F64,

    Bool,
    Str,

    Array {
        element: Box<Type>,
        length: usize,
    },

    Tensor {
        element: Box<Type>,
        shape: Vec<usize>,
    },

    Function {
        parameters: Vec<Type>,
        return_type: Box<Type>,
    },

    Void,
    Unknown,
}

impl Type {
    pub fn is_integer(&self) -> bool {
        matches!(self, Type::I64)
    }
    pub fn is_float(&self) -> bool {
        matches!(self, Type::F64)
    }
    pub fn is_numeric(&self) -> bool {
        self.is_integer() || self.is_float()
    }

    pub fn size_bytes(&self) -> Option<usize> {
        match self {
            Type::Bool => Some(1),
            Type::I64 | Type::F64 => Some(8),

            Type::Array { element, length } => element.size_bytes()?.checked_mul(*length),

            Type::Tensor { element, shape } => {
                let count = shape
                    .iter()
                    .try_fold(1usize, |total, &dimension| total.checked_mul(dimension))?;

                element.size_bytes()?.checked_mul(count)
            }

            Type::Void => Some(0),

            Type::Str | Type::Function { .. } | Type::Unknown => None,
        }
    }

    pub fn compatible_with(&self, other: &Type) -> bool {
        self == other || matches!(self, Type::Unknown) || matches!(other, Type::Unknown)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::I64 => write!(f, "i64"),
            Type::F64 => write!(f, "f64"),
            Type::Bool => write!(f, "bool"),
            Type::Str => write!(f, "str"),

            Type::Array { element, length } => {
                write!(f, "[{}; {}]", element, length)
            }

            Type::Tensor { element, shape } => {
                write!(f, "tensor<{}; {:?}>", element, shape)
            }

            Type::Function {
                parameters,
                return_type,
            } => {
                let params = parameters
                    .iter()
                    .map(|p| p.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");

                write!(f, "fn({}) -> {}", params, return_type)
            }

            Type::Void => write!(f, "void"),
            Type::Unknown => write!(f, "unknown"),
        }
    }
}
