use crate::{
    ast::{Expr, Program, Stmt},
    lexer::Token,
};
use std::{
    collections::HashSet,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
type R = Result<String, String>;
fn expr(e: &Expr) -> R {
    use Expr::*;
    use Token as T;
    Ok(match e {
        Integer(n) => format!("I({n}LL)"),
        Float(x) if x.is_finite() => format!("{x:e}"),
        Float(_) => return Err("nonfinite literal".into()),
        Boolean(b) => b.to_string(),
        Identifier(n) => format!("v_{n}"),
        String(s) => format!(
            "std::string(\"{}\",{})",
            s.bytes()
                .map(|b| format!("\\{b:03o}"))
                .collect::<std::string::String>(),
            s.len()
        ),
        Array(a) if a.is_empty() => return Err("empty array needs an element type".into()),
        Array(a) => format!(
            "V<std::decay_t<decltype({})>>{{{}}}",
            expr(&a[0])?,
            args(a)?
        ),
        Index { object, index } => format!("at({},{})", expr(object)?, expr(index)?),
        Call { name, arguments } => format!(
            "{}({})",
            if name == "print" {
                "print".into()
            } else {
                format!("f_{name}")
            },
            args(arguments)?
        ),
        Unary { operator, operand } => format!(
            "({}({}))",
            match operator {
                T::Minus => "-",
                T::Plus => "+",
                T::Not => "!",
                _ => return Err("unknown unary".into()),
            },
            expr(operand)?
        ),
        Binary {
            left,
            operator,
            right,
        } => {
            let (a, b) = (expr(left)?, expr(right)?);
            let op = match operator {
                T::Divide => return Ok(format!("divide({a},{b})")),
                T::Modulo => return Ok(format!("rem({a},{b})")),
                T::Power => return Ok(format!("power({a},{b})")),
                T::MatMul => return Ok(format!("mat({a},{b})")),
                T::Plus => "+",
                T::Minus => "-",
                T::Multiply => "*",
                T::EqualEqual => "==",
                T::NotEqual => "!=",
                T::Greater => ">",
                T::Less => "<",
                T::LessEqual => "<=",
                T::GreaterEqual => ">=",
                T::And => "&&",
                T::Or => "||",
                _ => return Err("unknown binary".into()),
            };
            format!("({a} {op} {b})")
        }
        Range { .. } => return Err("ranges require a loop".into()),
    })
}
fn args(a: &[Expr]) -> R {
    Ok(a.iter().map(expr).collect::<Result<Vec<_>, _>>()?.join(","))
}
type Names = HashSet<String>;
fn independent(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Identifier(n) => n == var,
        Expr::Integer(_) | Expr::Float(_) | Expr::Boolean(_) => true,
        Expr::Binary { left, right, .. } => independent(left, var) && independent(right, var),
        Expr::Unary { operand, .. } => independent(operand, var),
        _ => false,
    }
}
fn parallel(var: &str, range: &Expr, body: &[Stmt]) -> Result<Option<String>, String> {
    let Expr::Range { start, end } = range else {
        return Ok(None);
    };
    let [
        Stmt::Assign {
            target: Expr::Index { object, index },
            value,
        },
    ] = body
    else {
        return Ok(None);
    };
    let Expr::Identifier(dest) = object.as_ref() else {
        return Ok(None);
    };
    if !matches!(index.as_ref(), Expr::Identifier(i) if i==var)
        || dest == var
        || !independent(value, var)
    {
        return Ok(None);
    }
    Ok(Some(format!(
        "fill_range(v_{dest},{},{},[](I v_{var}){{return {};}});",
        expr(start)?,
        expr(end)?,
        expr(value)?
    )))
}
fn block(stmts: &[Stmt], mut names: Names) -> R {
    use Stmt::*;
    let mut s = String::new();
    for st in stmts {
        let line = match st {
            Let { name, value } => {
                names.insert(name.clone());
                format!("auto v_{name}={};", expr(value)?)
            }
            Assign { target, value } => {
                let decl = matches!(target,Expr::Identifier(n) if names.insert(n.clone()));
                format!(
                    "{}{}={};",
                    if decl { "auto " } else { "" },
                    expr(target)?,
                    expr(value)?
                )
            }
            Expression(e) => format!("{};", expr(e)?),
            Return(Some(e)) => format!("return {};", expr(e)?),
            Return(None) => "return;".into(),
            If {
                condition,
                then_branch,
                else_branch,
            } => format!(
                "if(bool({})){{ {} }}else{{ {} }}",
                expr(condition)?,
                block(then_branch, names.clone())?,
                block(else_branch.as_deref().unwrap_or_default(), names.clone())?
            ),
            While { condition, body } => format!(
                "while({}){{ {} }}",
                expr(condition)?,
                block(body, names.clone())?
            ),
            For {
                variable,
                iterable,
                body,
            }
            | ParallelFor {
                variable,
                iterable,
                body,
            } => {
                if matches!(st, ParallelFor { .. }) {
                    if let Some(line) = parallel(variable, iterable, body)? {
                        s.push_str(&line);
                        continue;
                    }
                    eprintln!("Zero: par uses serial fallback for this loop");
                }
                let mut local = names.clone();
                local.insert(variable.clone());
                let inner = block(body, local)?;
                if let Expr::Range { start, end } = iterable {
                    format!(
                        "{{I lo={},hi={};for(I idx=lo;idx<hi;++idx){{I v_{variable}=idx; {inner} }} }}",
                        expr(start)?,
                        expr(end)?
                    )
                } else {
                    format!("for(auto v_{variable}: {}){{ {inner} }}", expr(iterable)?)
                }
            }
            Gpu { body } => {
                eprintln!("Zero: gpu uses CPU fallback");
                format!("{{ {} }}", block(body, names.clone())?)
            }
            Function { .. } => continue,
            Model { .. } | Tensor { .. } => {
                return Err("model and tensor declarations are not executable yet".into());
            }
        };
        s.push_str(&line);
        s.push('\n');
    }
    Ok(s)
}
pub fn build(p: &Program, path: &Path, opt: u8, asm: bool) -> Result<(), String> {
    let mut code = include_str!("runtime.hpp").to_string();
    for st in &p.statements {
        if let Stmt::Function {
            name,
            parameters,
            body,
        } = st
        {
            let params = parameters
                .iter()
                .map(|n| format!("auto v_{n}"))
                .collect::<Vec<_>>()
                .join(",");
            code += &format!(
                "auto f_{name}({params}){{ {} }}\n",
                block(body, parameters.iter().cloned().collect())?
            );
        }
    }
    code += &format!(
        "int main(){{ {} return 0; }}",
        block(&p.statements, Names::new())?
    );
    let mut cmd = Command::new("clang++");
    cmd.args([
        "-std=c++20",
        "-fwrapv",
        "-Werror=return-type",
        "-x",
        "c++",
        "-",
    ])
    .arg(format!("-O{opt}"));
    if asm {
        cmd.arg("-S");
    } else {
        cmd.args(["-framework", "Accelerate"]);
    }
    let mut child = cmd
        .arg("-o")
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let write = child.stdin.take().unwrap().write_all(code.as_bytes());
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("native compilation failed".into());
    }
    write.map_err(|e| e.to_string())
}
