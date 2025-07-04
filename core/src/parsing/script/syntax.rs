use rhai::{Dynamic, Engine, EvalAltResult, EvalContext, Expression};

/// Implements the parser declaration custom command for the scripting parser rule.
fn parser_decl(
    context: &mut EvalContext,
    _inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    context.scope_mut().push("chars_used", 0_i64);
    Ok(Dynamic::UNIT)
}

/// Registers [parser_decl] to the given Rhai engine.
pub fn register_parser_decl(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["parser"], true, parser_decl)?;
    Ok(())
}

/// Implements the match custom command for the scripting parser rules. This assumes the input string is available as `s` and
/// the consumed character count is available as `chars_used`, as initialized by the `parser` command implemented by [parser_decl].
fn match_impl(
    context: &mut EvalContext,
    inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    let char_class = context.eval_expression_tree(&inputs[0])?.into_array()?;
    let input_str = context
        .scope()
        .get("s")
        .ok_or_else(|| EvalAltResult::from("parser context not available"))?
        .clone()
        .into_string()?;
    let match_res = char_class
        .iter()
        .map(|ch| {
            let as_string = ch.clone().into_string()?;
            if input_str.starts_with(&as_string) {
                Ok(Some(as_string))
            } else {
                Ok(None)
            }
        })
        .filter_map(|r: Result<_, EvalAltResult>| match r {
            Ok(Some(res)) => Some(res),
            _ => None,
        })
        .next();
    match match_res {
        Some(ch) => {
            let cu = context
                .scope()
                .get("chars_used")
                .ok_or_else(|| EvalAltResult::from("parser context not available"))?
                .as_int()?;
            if let Some(chars) = context.scope_mut().get_mut("chars_used") {
                *chars = Dynamic::from(cu + ch.len() as i64);
            }
            if let Some(inp) = context.scope_mut().get_mut("s") {
                *inp = Dynamic::from(input_str[ch.len()..].to_string());
            }
            Ok(ch.into())
        }
        None => Ok(Dynamic::UNIT),
    }
}

/// Registers [match_impl] as a custom syntax `match <expr>` to the given Rhai engine.
pub fn register_match(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["match", "$expr$"], true, match_impl)?;
    Ok(())
}

/// Implements the lookahead custom command. This assumes the input string is available as `s`.
fn lookahead_impl(
    context: &mut EvalContext,
    inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    let char_class = context.eval_expression_tree(&inputs[0])?.into_array()?;
    let input_str = context
        .scope()
        .get("s")
        .ok_or_else(|| EvalAltResult::from("parser context not available"))?
        .clone()
        .into_string()?;
    let match_res = char_class
        .iter()
        .map(|ch| {
            let as_string = ch.clone().into_string()?;
            if input_str.starts_with(&as_string) {
                Ok(true)
            } else {
                Ok(false)
            }
        })
        .filter_map(|r: Result<_, EvalAltResult>| match r {
            Ok(found) => Some(found),
            _ => None,
        })
        .reduce(|a, b| a | b);
    match match_res {
        Some(res) => Ok(Dynamic::from(res)),
        None => Ok(Dynamic::UNIT),
    }
}

/// Registers [lookahead_impl] as a custom syntax `lookahead <expr>` to the given Rhai engine.
pub fn register_lookahead(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["lookahead", "$expr$"], true, lookahead_impl)?;
    Ok(())
}

/// Implements the rewind custom command for the script parser. This assumes that the input string is available as `s`and
/// the consumed character count is available as `chars_used`, as initialized by the `parser` command implemented by [parser_decl].
fn rewind_impl(
    context: &mut EvalContext,
    inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    let expr_res = context.eval_expression_tree(&inputs[0])?;
    if expr_res.is_unit() {
        return Ok(Dynamic::UNIT);
    }
    let to_restore = expr_res.into_string()?;
    let restore_len = to_restore.len();
    let input_str = context
        .scope()
        .get("s")
        .ok_or_else(|| EvalAltResult::from("parser context not available"))?
        .clone()
        .into_string()?;
    if let Some(inp) = context.scope_mut().get_mut("s") {
        *inp = Dynamic::from(to_restore + input_str.as_str());
    }
    let cu = context
        .scope()
        .get("chars_used")
        .ok_or_else(|| EvalAltResult::from("parser context not available"))?
        .as_int()?;
    if let Some(chars) = context.scope_mut().get_mut("chars_used") {
        *chars = Dynamic::from(cu - restore_len as i64);
    }
    Ok(Dynamic::UNIT)
}

/// Registers [rewind_impl] as custom syntax `rewind <expr>` to the given Rhai engine.
pub fn register_rewind(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["rewind", "$expr$"], true, rewind_impl)?;
    Ok(())
}

/// Implementation of the character class custom command for the script parser rules. This sorts an array given to it in descending
/// order of string length and assigns the result to a given variable name.
fn class_impl(
    context: &mut EvalContext,
    inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    let char_class = context.eval_expression_tree(&inputs[1])?.into_array()?;
    let mut chars = char_class
        .into_iter()
        .map(|c| c.into_string())
        .collect::<Result<Vec<_>, _>>()?;
    chars.sort_by_key(|a| std::cmp::Reverse(a.len()));
    let chars_dyn = chars.into_iter().map(Dynamic::from).collect();
    let var_name = inputs[0]
        .get_string_value()
        .ok_or_else(|| EvalAltResult::from("invalid character class specification"))?;
    context
        .scope_mut()
        .push(var_name, Dynamic::from_array(chars_dyn));
    Ok(Dynamic::UNIT)
}

/// Registers [class_impl] as custom syntax `charclass <ident> :: <expr>` to the given Rhai engine.
pub fn register_class(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["charclass", "$ident$", "::", "$expr$"], true, class_impl)?;
    Ok(())
}

/// Implementation of the checkpoint custom command. This stores the current value of the input string and characters used value
/// to internal variables named based on the given checkpoint name.
fn checkpoint_impl(
    context: &mut EvalContext,
    inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    let cp_name = inputs[0]
        .get_string_value()
        .ok_or_else(|| EvalAltResult::from("invalid character class specification"))?;

    let input_str = context
        .scope()
        .get("s")
        .ok_or_else(|| EvalAltResult::from("parser context not available"))?
        .clone();
    context.scope_mut().push(format!("_{cp_name}_s"), input_str);

    let cu = context
        .scope()
        .get("chars_used")
        .ok_or_else(|| EvalAltResult::from("parser context not available"))?
        .clone();
    context.scope_mut().push(format!("_{cp_name}_cu"), cu);

    Ok(Dynamic::UNIT)
}

/// Registers [checkpoint_impl] as custom syntax `checkpoint <ident>` to the given Rhai engine.
pub fn register_checkpoint(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["checkpoint", "$ident$"], true, checkpoint_impl)?;
    Ok(())
}

/// Implementation of the restore custom command. This writes the values of the checkpoint variables back to their sources.
/// The inverse of [checkpoint_impl].
fn restore_impl(
    context: &mut EvalContext,
    inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    let cp_name = inputs[0]
        .get_string_value()
        .ok_or_else(|| EvalAltResult::from("invalid character class specification"))?;

    let input_str = context
        .scope()
        .get(&format!("_{cp_name}_s"))
        .ok_or_else(|| EvalAltResult::from(format!("checkpoint {cp_name} not available")))?
        .clone();
    context.scope_mut().get_mut("s").map(|s| *s = input_str);

    let cu = context
        .scope()
        .get(&format!("_{cp_name}_cu"))
        .ok_or_else(|| EvalAltResult::from(format!("checkpoint {cp_name} not available")))?
        .clone();
    context
        .scope_mut()
        .get_mut("chars_used")
        .map(|chars_used| *chars_used = cu);

    Ok(Dynamic::UNIT)
}

/// Registers [restore_impl] as custom syntax `restore <ident>` to the given Rhai engine.
pub fn register_restore(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["restore", "$ident$"], true, restore_impl)?;
    Ok(())
}
