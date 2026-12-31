use crate::{ast, hir};
use std::collections::HashMap;

//Union-Find(DSU)
#[derive(Debug, Clone)]
pub struct TypeTableDSU {
    // Union-Find の親ポインタ
    parent: Vec<usize>,
    // 各ノードの現在の型情報
    types: Vec<hir::Type>,
    // 型制約
    constraints: Vec<TypeConstraint>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypeConstraint {
    Any,
    Integer,
    Float,
}
impl TypeTableDSU {
    pub fn new() -> Self {
        Self {
            parent: Vec::new(),
            types: Vec::new(),
            constraints: Vec::new(),
        }
    }

    pub fn new_type_var(&mut self) -> hir::TypeId {
        self.new_type_var_with_constraint(TypeConstraint::Any)
    }

    fn new_type_var_with_constraint(&mut self, constraint: TypeConstraint) -> hir::TypeId {
        let id = self.parent.len();

        self.parent.push(id);
        self.types.push(hir::Type::Unknown(id));
        self.constraints.push(constraint);

        hir::TypeId(id)
    }

    pub fn new_int_var(&mut self) -> hir::TypeId {
        self.new_type_var_with_constraint(TypeConstraint::Integer)
    }

    pub fn new_float_var(&mut self) -> hir::TypeId {
        self.new_type_var_with_constraint(TypeConstraint::Float)
    }

    /// 既知の具象型（例: hir::Type::I32）を登録してそのIDを返す
    pub fn new_concrete(&mut self, ty: hir::Type) -> hir::TypeId {
        let id = self.parent.len();
        self.parent.push(id);
        self.types.push(ty);
        self.constraints.push(TypeConstraint::Any);
        hir::TypeId(id)
    }

    /// 代表元（根）を探索する（経路圧縮付き）
    pub fn find(&mut self, x: hir::TypeId) -> hir::TypeId {
        let mut root = x.0;
        let mut x = x.0;
        while root != self.parent[root] {
            root = self.parent[root];
        }
        // 経路圧縮
        while x != root {
            let next = self.parent[x];
            self.parent[x] = root;
            x = next;
        }
        hir::TypeId(root)
    }

    /// 2つの型IDを統合（単一化 / Unify）する
    pub fn unify(&mut self, a: hir::TypeId, b: hir::TypeId) -> Result<(), String> {
        let root_a = self.find(a).0;
        let root_b = self.find(b).0;

        if root_a == root_b {
            return Ok(());
        }

        let type_a = self.types[root_a].clone();
        let type_b = self.types[root_b].clone();

        let constraint_a = self.constraints[root_a];
        let constraint_b = self.constraints[root_b];

        let constraint = match (constraint_a, constraint_b) {
            (TypeConstraint::Any, c) | (c, TypeConstraint::Any) => c,
            (a, b) if a == b => a,
            _ => return Err("Type mismatch: incompatible numeric types".into()),
        };

        let concrete = match (&type_a, &type_b) {
            (hir::Type::Unknown(_), hir::Type::Unknown(_)) => None,
            (hir::Type::Unknown(_), ty) | (ty, hir::Type::Unknown(_)) => Some(ty.clone()),
            (a, b) if a == b => Some(a.clone()),
            (a, b) => {
                return Err(format!("Type mismatch: cannot match {a:?} with {b:?}"));
            }
        };

        if let Some(ref ty) = concrete {
            let valid = match constraint {
                TypeConstraint::Any => true,
                TypeConstraint::Integer => matches!(
                    ty,
                    hir::Type::I8
                        | hir::Type::I16
                        | hir::Type::I32
                        | hir::Type::I64
                        | hir::Type::I128
                        | hir::Type::U8
                        | hir::Type::U16
                        | hir::Type::U32
                        | hir::Type::U64
                        | hir::Type::U128
                ),
                TypeConstraint::Float => {
                    matches!(ty, hir::Type::F32 | hir::Type::F64)
                }
            };

            if !valid {
                return Err(format!("Type mismatch: {ty:?} violates {constraint:?}"));
            }
        }

        self.parent[root_b] = root_a;
        self.constraints[root_a] = constraint;

        if let Some(ty) = concrete {
            self.types[root_a] = ty;
        }

        Ok(())
    }

    /// 最終的に確定した型を取得する
    pub fn get_type(&mut self, id: hir::TypeId) -> hir::Type {
        let root = self.find(id).0;
        self.types[root].clone()
    }
}

struct NormalizeContext<'a> {
    type_ids: &'a [hir::TypeId],
    types: &'a hir::TypeTable,
    variables: &'a hir::VarTable,
}

fn normalize_expr_typed(expr: &mut hir::ExprTyped, ctx: &NormalizeContext) {
    expr.1 = ctx.type_ids[expr.1.0];

    let ty = &ctx.types.types[expr.1.0];

    match &expr.0 {
        hir::Expr::UnknownInt(_) | hir::Expr::UnknownFloat(_) => {
            finalize_number_type(&mut expr.0, ty);
        }
        _ => normalize_expr(&mut expr.0, ctx),
    }
}

fn normalize_expr(expr: &mut hir::Expr, ctx: &NormalizeContext) {
    match expr {
        hir::Expr::BinaryOp { left, right, .. } => {
            normalize_expr_typed(left, ctx);
            normalize_expr_typed(right, ctx);
        }
        hir::Expr::UnaryOp { target, .. } => {
            normalize_expr_typed(target, ctx);
        }
        hir::Expr::Call { args, .. } => {
            // normalize_expr_typed(calee, type_ids);

            for arg in args {
                normalize_expr_typed(arg, ctx);
            }
        }
        hir::Expr::Function { body, .. } => {
            normalize_block(body, ctx);
        }
        _ => {}
    }
}

fn finalize_number_type(expr: &mut hir::Expr, ty: &hir::Type) {
    let v = match expr {
        hir::Expr::UnknownInt(v) | hir::Expr::UnknownFloat(v) => v,
        _ => return,
    };

    let new_expr = match ty {
        hir::Type::I8 => hir::Expr::I8(v.parse().unwrap()),
        hir::Type::I16 => hir::Expr::I16(v.parse().unwrap()),
        hir::Type::I32 => hir::Expr::I32(v.parse().unwrap()),
        hir::Type::I64 => hir::Expr::I64(v.parse().unwrap()),
        hir::Type::I128 => hir::Expr::I128(v.parse().unwrap()),
        hir::Type::U8 => hir::Expr::U8(v.parse().unwrap()),
        hir::Type::U16 => hir::Expr::U16(v.parse().unwrap()),
        hir::Type::U32 => hir::Expr::U32(v.parse().unwrap()),
        hir::Type::U64 => hir::Expr::U64(v.parse().unwrap()),
        hir::Type::U128 => hir::Expr::U128(v.parse().unwrap()),
        hir::Type::F32 => hir::Expr::F32(v.parse().unwrap()),
        hir::Type::F64 => hir::Expr::F64(v.parse().unwrap()),
        _ => panic!("value must be a number, got {:?}", ty),
    };

    *expr = new_expr;
}

fn normalize_block(block: &mut hir::Block, ctx: &NormalizeContext) {
    for stmt in &mut block.0 {
        normalize_stmt(stmt, ctx);
    }
}

fn normalize_stmt(stmt: &mut hir::Stmt, ctx: &NormalizeContext) {
    match stmt {
        hir::Stmt::Assign { value, .. } | hir::Stmt::Return(value) => {
            normalize_expr_typed(value, ctx);
        }
        hir::Stmt::Expr(expr) => {
            normalize_expr(expr, ctx);
        }
        hir::Stmt::Let {
            variable,
            initiator,
        } => {
            if let Some(expr) = initiator {
                let var = &ctx.variables.vars[variable.0];
                let ty = &ctx.types.types[var.ty.0];

                match expr {
                    hir::Expr::UnknownInt(_) | hir::Expr::UnknownFloat(_) => {
                        finalize_number_type(expr, ty);
                    }
                    _ => normalize_expr(expr, ctx),
                }
            }
        }
        hir::Stmt::For { iter, body, .. } => {
            normalize_expr_typed(iter, ctx);
            normalize_block(body, ctx);
        }
        hir::Stmt::If {
            cond,
            body,
            else_branch,
        } => {
            normalize_expr_typed(cond, ctx);
            normalize_block(body, ctx);

            if let Some(block) = else_branch {
                normalize_block(block, ctx);
            }
        }
        hir::Stmt::While { cond, body } => {
            normalize_expr_typed(cond, ctx);
            normalize_block(body, ctx);
        }
        hir::Stmt::Break | hir::Stmt::Continue => {}
    }
}

pub fn program_analyzer(program_val: ast::Program) -> hir::Program {
    let mut type_manager = TypeTableDSU::new();
    let mut variables: HashMap<String, hir::VarId> = HashMap::new();
    let mut var_table = hir::VarTable { vars: Vec::new() };
    let mut statements = Vec::new();

    for line in program_val {
        statements.push(stmt_analyzer(
            line,
            &mut type_manager,
            &mut var_table,
            &mut variables,
            0,
        ));
    }

    // ここから後処理
    for id in 0..type_manager.parent.len() {
        let root = type_manager.find(hir::TypeId(id)).0;

        if !matches!(type_manager.types[root], hir::Type::Unknown(_)) {
            continue;
        }

        type_manager.types[root] = match type_manager.constraints[root] {
            TypeConstraint::Integer => hir::Type::I64,
            TypeConstraint::Float => hir::Type::F64,
            TypeConstraint::Any => continue,
        };
    }

    let mut type_table = hir::TypeTable {
        types: Vec::new(),
        ids: HashMap::new(),
    };

    let mut type_ids = Vec::new();

    for id in 0..type_manager.parent.len() {
        let ty = type_manager.get_type(hir::TypeId(id));

        let type_id = if let Some(&id) = type_table.ids.get(&ty) {
            id
        } else {
            let id = hir::TypeId(type_table.types.len());
            type_table.types.push(ty.clone());
            type_table.ids.insert(ty, id);
            id
        };

        type_ids.push(type_id);
    }

    for var in &mut var_table.vars {
        var.ty = type_ids[var.ty.0];
    }
    let ctx = NormalizeContext {
        type_ids: &type_ids,
        types: &type_table,
        variables: &var_table,
    };
    for stmt in &mut statements {
        normalize_stmt(stmt, &ctx);
    }

    hir::Program {
        statements,
        variables: var_table,
        types: type_table,
    }
}

pub fn stmt_analyzer(
    statement: ast::Stmt,
    type_manager: &mut TypeTableDSU,
    var_table: &mut hir::VarTable,
    variables: &mut HashMap<String, hir::VarId>,
    loop_depth: usize,
) -> hir::Stmt {
    match statement {
        ast::Stmt::Assign { target, op, value } => {
            let target_id = *variables
                .get(&target)
                .unwrap_or_else(|| panic!("{target} is not defined."));
            let target_id_usize = match target_id {
                hir::VarId(x) => x,
            };
            let target_type_id = var_table.vars[target_id_usize].ty;
            let hir_value = expr_analyzer(value, type_manager, var_table, variables);
            type_manager
                .unify(target_type_id, hir_value.1)
                .expect("Type mismatch in assignment");
            hir::Stmt::Assign {
                target: target_id,
                op,
                value: hir_value,
            }
        }
        ast::Stmt::Break => {
            if loop_depth == 0 {
                panic!("`break` cannot be used outside of a loop");
            }
            hir::Stmt::Break
        }
        ast::Stmt::Continue => {
            if loop_depth == 0 {
                panic!("`continue` cannot be used outside of a loop");
            }
            hir::Stmt::Continue
        }
        ast::Stmt::Expr(expr) => {
            let (expr_hir, _) = expr_analyzer(expr, type_manager, var_table, variables);
            hir::Stmt::Expr(expr_hir)
        }
        ast::Stmt::For { var, iter, body } => {
            let iter_expr_typed = expr_analyzer(iter, type_manager, var_table, variables);
            let new_var_type_id = type_manager.new_type_var();
            type_manager
                .unify(new_var_type_id, iter_expr_typed.1)
                .expect("Type mismatch in for-loop iterator");
            let var_id = hir::VarId(var_table.vars.len());
            var_table.vars.push(hir::VarInfo {
                name: var.clone(),
                ty: new_var_type_id,
            });
            let mut body_vars = variables.clone();
            let mut body_block = Vec::new();
            body_vars.insert(var, var_id);

            for stmt in body {
                body_block.push(stmt_analyzer(
                    stmt,
                    type_manager,
                    var_table,
                    &mut body_vars,
                    loop_depth + 1,
                ));
            }
            hir::Stmt::For {
                var: var_id,
                iter: iter_expr_typed,
                body: hir::Block(body_block),
            }
        }
        ast::Stmt::If {
            cond,
            body,
            else_branch,
        } => {
            let cond_expr_typed = expr_analyzer(cond, type_manager, var_table, variables);
            let bool_id = type_manager.new_concrete(hir::Type::Bool);
            type_manager
                .unify(cond_expr_typed.1, bool_id)
                .expect("Condition of if statement must be of type Bool");

            let mut body_vars = variables.clone();
            let mut body_block = Vec::new();
            for stmt in body {
                body_block.push(stmt_analyzer(
                    stmt,
                    type_manager,
                    var_table,
                    &mut body_vars,
                    loop_depth,
                ));
            }

            let else_branch = match else_branch {
                Some(else_stmts) => {
                    let mut else_vars = variables.clone();
                    let mut else_block = Vec::new();
                    for stmt in else_stmts {
                        else_block.push(stmt_analyzer(
                            stmt,
                            type_manager,
                            var_table,
                            &mut else_vars,
                            loop_depth,
                        ));
                    }
                    Some(hir::Block(else_block))
                }
                None => None,
            };
            hir::Stmt::If {
                cond: cond_expr_typed,
                body: hir::Block(body_block),
                else_branch,
            }
        }
        ast::Stmt::Let {
            variable,
            initiator,
        } => {
            let (name, type_annot) = variable;

            if variables.contains_key(&name) {
                panic!("Variable `{name}` is already declared in this scope.");
            }

            let (var_expr, var_type_id): (Option<hir::Expr>, hir::TypeId) =
                match (type_annot, initiator) {
                    // let x;
                    (None, None) => {
                        panic!(
                            "Variable `{name}` needs either a type annotation or an initializer."
                        );
                    }

                    // let x: i32;
                    (Some(type_str), None) => {
                        let annot_type = hir::Type::from_str(&type_str)
                            .unwrap_or_else(|| panic!("Unknown type `{type_str}`"));

                        (None, type_manager.new_concrete(annot_type))
                    }

                    // let x = expr;
                    (None, Some(init_expr)) => {
                        match expr_analyzer(init_expr, type_manager, var_table, variables) {
                            (e, t) => (Some(e), t),
                        }
                    }

                    // let x: i32 = expr;
                    (Some(type_str), Some(init_expr)) => {
                        let init_expr =
                            expr_analyzer(init_expr, type_manager, var_table, variables);
                        let init_type_id = init_expr.1;

                        let annot_type = hir::Type::from_str(&type_str)
                            .unwrap_or_else(|| panic!("Unknown type `{type_str}`"));

                        let annot_type_id = type_manager.new_concrete(annot_type);

                        type_manager
                            .unify(annot_type_id, init_type_id)
                            .expect("Type mismatch between type annotation and initializer");

                        (Some(init_expr.0), annot_type_id)
                    }
                };
            let var_id = hir::VarId(var_table.vars.len());
            var_table.vars.push(hir::VarInfo {
                name: name.clone(),
                ty: var_type_id,
            });
            variables.insert(name, var_id);
            hir::Stmt::Let {
                variable: var_id,
                initiator: var_expr,
            }
        }
        ast::Stmt::Return(expr) => {
            let expr_typed = expr_analyzer(expr, type_manager, var_table, variables);
            hir::Stmt::Return(expr_typed)
        }
        ast::Stmt::While { cond, body } => {
            let cond_expr_typed = expr_analyzer(cond, type_manager, var_table, variables);
            let bool_id = type_manager.new_concrete(hir::Type::Bool);
            type_manager
                .unify(cond_expr_typed.1, bool_id)
                .expect("Condition of while loop must be of type Bool");

            let mut body_vars = variables.clone();
            let mut body_block = Vec::new();
            for stmt in body {
                body_block.push(stmt_analyzer(
                    stmt,
                    type_manager,
                    var_table,
                    &mut body_vars,
                    loop_depth + 1,
                ));
            }
            hir::Stmt::While {
                cond: cond_expr_typed,
                body: hir::Block(body_block),
            }
        }
    }
}

pub fn expr_analyzer(
    expr_val: ast::Expr,
    type_manager: &mut TypeTableDSU,
    var_table: &mut hir::VarTable,
    variables: &mut HashMap<String, hir::VarId>,
) -> hir::ExprTyped {
    match expr_val {
        ast::Expr::Char(c) => (
            hir::Expr::Char(c),
            type_manager.new_concrete(hir::Type::Char),
        ),
        ast::Expr::Int(value) => {
            let ty = type_manager.new_int_var();
            (hir::Expr::UnknownInt(value), ty)
        }

        ast::Expr::Float(value) => {
            let ty = type_manager.new_float_var();
            (hir::Expr::UnknownFloat(value), ty)
        }
        ast::Expr::String(s) => (
            hir::Expr::String(s),
            type_manager.new_concrete(hir::Type::String),
        ),
        ast::Expr::True => (
            hir::Expr::Bool(true),
            type_manager.new_concrete(hir::Type::Bool),
        ),
        ast::Expr::False => (
            hir::Expr::Bool(false),
            type_manager.new_concrete(hir::Type::Bool),
        ),
        ast::Expr::Variable(name) => {
            let var = *variables
                .get(&name)
                .unwrap_or_else(|| panic!("Variable `{name}` is not defined."));
            let type_id = var_table.vars[var.0].ty;
            (hir::Expr::Variable(var), type_id)
        }
        ast::Expr::BinaryOp { left, op, right } => {
            let left_expr_typed = expr_analyzer(*left, type_manager, var_table, variables);
            let right_expr_typed = expr_analyzer(*right, type_manager, var_table, variables);
            let result_type_id = match op {
                // 比較演算子: 左右の型が同じで、結果は Bool
                ast::BinaryOpKind::Equal
                | ast::BinaryOpKind::NotEqual
                | ast::BinaryOpKind::Greater
                | ast::BinaryOpKind::Less
                | ast::BinaryOpKind::GreaterEqual
                | ast::BinaryOpKind::LessEqual => {
                    type_manager
                        .unify(left_expr_typed.1, right_expr_typed.1)
                        .expect("Type mismatch in comparison");
                    type_manager.new_concrete(hir::Type::Bool)
                }
                // 論理演算子: 左右とも Bool で、結果も Bool
                ast::BinaryOpKind::LogAnd | ast::BinaryOpKind::LogOr => {
                    let bool_id = type_manager.new_concrete(hir::Type::Bool);
                    type_manager
                        .unify(left_expr_typed.1, bool_id)
                        .expect("Left operand of logical op must be Bool");
                    type_manager
                        .unify(right_expr_typed.1, bool_id)
                        .expect("Right operand of logical op must be Bool");
                    bool_id
                }
                // 範囲演算子 (1..10)
                ast::BinaryOpKind::Range => {
                    type_manager
                        .unify(left_expr_typed.1, right_expr_typed.1)
                        .expect("Range operands must have same type");
                    left_expr_typed.1
                }
                // 算術・ビット演算: 左右の型が同じで、結果もその型
                _ => {
                    type_manager
                        .unify(left_expr_typed.1, right_expr_typed.1)
                        .expect("Arithmetic operands must have same type");
                    left_expr_typed.1
                }
            };
            (
                hir::Expr::BinaryOp {
                    left: Box::new(left_expr_typed),
                    op,
                    right: Box::new(right_expr_typed),
                },
                result_type_id,
            )
        }
        ast::Expr::UnaryOp { target, op } => {
            let target_expr_typed = expr_analyzer(*target, type_manager, var_table, variables);
            let result_type_id = match op {
                ast::UnaryOpKind::Not => {
                    let bool_id = type_manager.new_concrete(hir::Type::Bool);
                    type_manager
                        .unify(target_expr_typed.1, bool_id)
                        .expect("Operand of logical NOT must be Bool");
                    bool_id
                }
                _ => target_expr_typed.1,
            };
            (
                hir::Expr::UnaryOp {
                    target: Box::new(target_expr_typed),
                    op,
                },
                result_type_id,
            )
        }
        ast::Expr::Call { calee, args } => {
            let mut args_expr_typed = Vec::new();
            for arg in args {
                args_expr_typed.push(expr_analyzer(arg, type_manager, var_table, variables));
            }
            (
                hir::Expr::Call {
                    // calee: Box::new(expr_analyzer(
                    //     *calee,
                    //     type_manager,
                    //     var_table,
                    //     variables,
                    // )),
                    calee,
                    args: args_expr_typed,
                },
                type_manager.new_type_var(), // TODO: ちゃんと型推論書く
            )
        }
        ast::Expr::Function { name, args, body } => {
            let function_type_id = type_manager.new_type_var(); // TODO: ちゃんと型推論書く
            if let Some(name) = name {
                let function_id = hir::VarId(var_table.vars.len());
                var_table.vars.push(hir::VarInfo {
                    name: name.clone(),
                    ty: function_type_id,
                });
                variables.insert(name, function_id);
            }
            let mut arg_var_ids = Vec::new();
            let mut body_vars = variables.clone();
            for (argname, typename) in args {
                if body_vars.contains_key(&argname) {
                    panic!("Variable `{argname}` is already declared in this scope.");
                }
                let var_id = hir::VarId(var_table.vars.len());
                let var_type_id = if let Some(typename) = typename {
                    type_manager.new_concrete(
                        hir::Type::from_str(&typename.as_str())
                            .unwrap_or_else(|| panic!("Unknown type `{typename}`")),
                    )
                } else {
                    type_manager.new_type_var()
                };
                var_table.vars.push(hir::VarInfo {
                    name: argname.clone(),
                    ty: var_type_id,
                });
                body_vars.insert(argname, var_id);
                arg_var_ids.push(var_id);
            }
            let mut body_block = Vec::new();
            for stmt in body {
                body_block.push(stmt_analyzer(
                    stmt,
                    type_manager,
                    var_table,
                    &mut body_vars,
                    0,
                ));
            }
            (
                hir::Expr::Function {
                    args: arg_var_ids,
                    body: hir::Block(body_block),
                },
                function_type_id,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_let_and_assign_success() {
        // let x: i64 = 10; x = 20;
        let program = vec![
            ast::Stmt::Let {
                variable: ("x".into(), Some("i64".into())),
                initiator: Some(ast::Expr::Int("10".into())),
            },
            ast::Stmt::Assign {
                target: "x".into(),
                op: None,
                value: ast::Expr::Int("20".into()),
            },
        ];

        let result = program_analyzer(program);

        let ty = *result
            .types
            .ids
            .get(&hir::Type::I64)
            .expect("i64 is not registered");

        let x = match &result.statements[0] {
            hir::Stmt::Let { variable, .. } => *variable,
            _ => panic!("Expected Let statement"),
        };

        assert_eq!(
            result.statements,
            vec![
                hir::Stmt::Let {
                    variable: x,
                    initiator: Some(hir::Expr::I64(10)),
                },
                hir::Stmt::Assign {
                    target: x,
                    op: None,
                    value: (hir::Expr::I64(20), ty),
                },
            ]
        );

        assert_eq!(result.variables.vars.len(), 1);
        assert_eq!(result.variables.vars[0].name, "x");
        assert_eq!(result.variables.vars[0].ty, ty);
    }

    #[test]
    fn test_before_let_and_assign_success() {
        // let x: i64; x = 20;
        let program = vec![
            ast::Stmt::Let {
                variable: ("x".into(), Some("i64".into())),
                initiator: None,
            },
            ast::Stmt::Assign {
                target: "x".into(),
                op: None,
                value: ast::Expr::Int("20".into()),
            },
        ];

        let result = program_analyzer(program);

        let ty = *result
            .types
            .ids
            .get(&hir::Type::I64)
            .expect("i64 is not registered");

        let x = match &result.statements[0] {
            hir::Stmt::Let { variable, .. } => *variable,
            _ => panic!("Expected Let statement"),
        };

        assert_eq!(
            result.statements,
            vec![
                hir::Stmt::Let {
                    variable: x,
                    initiator: None,
                },
                hir::Stmt::Assign {
                    target: x,
                    op: None,
                    value: (hir::Expr::I64(20), ty),
                },
            ]
        );

        assert_eq!(result.variables.vars.len(), 1);
        assert_eq!(result.variables.vars[0].name, "x");
        assert_eq!(result.variables.vars[0].ty, ty);
    }

    #[test]
    #[should_panic(expected = "already declared")]
    fn test_let_duplicate_panic() {
        // let x = 10; let x = 20;
        let program = vec![
            ast::Stmt::Let {
                variable: ("x".into(), None),
                initiator: Some(ast::Expr::Int("10".into())),
            },
            ast::Stmt::Let {
                variable: ("x".into(), None),
                initiator: Some(ast::Expr::Int("20".into())),
            },
        ];
        let _ = program_analyzer(program);
    }

    #[test]
    #[should_panic(expected = "Type mismatch")]
    fn test_let_type_mismatch_panic() {
        // let x: bool = 10;
        let program = vec![ast::Stmt::Let {
            variable: ("x".into(), Some("bool".into())),
            initiator: Some(ast::Expr::Int("10".into())),
        }];
        let _ = program_analyzer(program);
    }

    #[test]
    fn test_if_and_while_success() {
        // if (true) { let x: i32 = 10; } while (false) { break; continue; }
        let program = vec![
            ast::Stmt::If {
                cond: ast::Expr::True,
                body: vec![ast::Stmt::Let {
                    variable: ("x".into(), Some("i32".into())),
                    initiator: Some(ast::Expr::Int("10".into())),
                }],
                else_branch: None,
            },
            ast::Stmt::While {
                cond: ast::Expr::False,
                body: vec![ast::Stmt::Break, ast::Stmt::Continue],
            },
        ];

        let result = program_analyzer(program);

        let i32_id = *result.types.ids.get(&hir::Type::I32).unwrap();
        let bool_id = *result.types.ids.get(&hir::Type::Bool).unwrap();

        // If
        let hir::Stmt::If {
            cond,
            body,
            else_branch,
        } = &result.statements[0]
        else {
            panic!("Expected If statement");
        };

        assert_eq!(cond, &(hir::Expr::Bool(true), bool_id));
        assert!(else_branch.is_none());

        let hir::Stmt::Let {
            variable: _,
            initiator,
        } = &body.0[0]
        else {
            panic!("Expected Let statement");
        };

        assert_eq!(initiator, &Some(hir::Expr::I32(10)));

        // While
        let hir::Stmt::While { cond, body } = &result.statements[1] else {
            panic!("Expected While statement");
        };

        assert_eq!(cond, &(hir::Expr::Bool(false), bool_id));
        assert_eq!(
            *body,
            hir::Block(vec![hir::Stmt::Break, hir::Stmt::Continue,])
        );

        // Variable table
        assert_eq!(result.variables.vars.len(), 1);
        assert_eq!(result.variables.vars[0].name, "x");
        assert_eq!(result.variables.vars[0].ty, i32_id);
    }

    #[test]
    #[should_panic(expected = "outside of a loop")]
    fn test_break_outside_loop_panic() {
        let program = vec![ast::Stmt::Break];
        let _ = program_analyzer(program);
    }

    #[test]
    fn test_for_loop_success() {
        // for i in 1..10 { let x = i; }
        let program = vec![ast::Stmt::For {
            var: "i".into(),
            iter: ast::Expr::BinaryOp {
                left: Box::new(ast::Expr::Int("1".into())),
                op: ast::BinaryOpKind::Range,
                right: Box::new(ast::Expr::Int("10".into())),
            },
            body: vec![ast::Stmt::Let {
                variable: ("x".into(), None),
                initiator: Some(ast::Expr::Variable("i".into())),
            }],
        }];

        let result = program_analyzer(program);

        let ty = *result.types.ids.get(&hir::Type::I64).unwrap();

        let hir::Stmt::For { var, iter, body } = &result.statements[0] else {
            panic!("Expected For statement");
        };

        assert_eq!(
            iter,
            &(
                hir::Expr::BinaryOp {
                    left: Box::new((hir::Expr::I64(1), ty)),
                    op: hir::BinaryOpKind::Range,
                    right: Box::new((hir::Expr::I64(10), ty)),
                },
                ty,
            )
        );

        let hir::Stmt::Let {
            variable,
            initiator,
        } = &body.0[0]
        else {
            panic!("Expected Let statement");
        };

        assert_ne!(var, variable);

        assert_eq!(initiator, &Some(hir::Expr::Variable(*var)));

        assert_eq!(result.variables.vars.len(), 2);
        assert_eq!(result.variables.vars[0].name, "i");
        assert_eq!(result.variables.vars[0].ty, ty);
        assert_eq!(result.variables.vars[1].name, "x");
        assert_eq!(result.variables.vars[1].ty, ty);
    }
}
