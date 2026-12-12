use crate::lexer::Token;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Integer(i64),
    Float(f64),
    String(String),
    Boolean(bool),
    Identifier(String),

    Binary {
        left: Box<Expr>,
        operator: Token,
        right: Box<Expr>,
    },

    Unary {
        operator: Token,
        operand: Box<Expr>,
    },

    Call {
        name: String,
        arguments: Vec<Expr>,
    },

    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },

    Array(Vec<Expr>),

    Range {
        start: Box<Expr>,
        end: Box<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let {
        name: String,
        value: Expr,
    },

    Assign {
        target: Expr,
        value: Expr,
    },

    Expression(Expr),

    Function {
        name: String,
        parameters: Vec<String>,
        body: Vec<Stmt>,
    },

    Return(Option<Expr>),

    If {
        condition: Expr,
        then_branch: Vec<Stmt>,
        else_branch: Option<Vec<Stmt>>,
    },

    For {
        variable: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },

    While {
        condition: Expr,
        body: Vec<Stmt>,
    },

    ParallelFor {
        variable: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },

    Gpu {
        body: Vec<Stmt>,
    },

    Model {
        name: String,
        body: Vec<Stmt>,
    },

    Tensor {
        name: String,
        value: Option<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}
