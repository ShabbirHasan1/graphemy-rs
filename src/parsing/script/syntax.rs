use rhai::{Dynamic, Engine, EvalAltResult, EvalContext, Expression};

fn parser_decl(
    context: &mut EvalContext,
    _inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    context.scope_mut().push("chars_used", 0_i64);
    Ok(Dynamic::UNIT)
}

pub fn register_parser_decl(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["parser"], true, parser_decl)?;
    Ok(())
}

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
            context
                .scope_mut()
                .get_mut("chars_used")
                .map(|chars| *chars = Dynamic::from(cu + ch.len() as i64));
            context
                .scope_mut()
                .get_mut("s")
                .map(|inp| *inp = Dynamic::from(input_str[ch.len()..].to_string()));
            Ok(ch.into())
        }
        None => Ok(Dynamic::UNIT),
    }
}

pub fn register_match(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["match", "$expr$"], true, match_impl)?;
    Ok(())
}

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

pub fn register_lookahead(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["lookahead", "$expr$"], true, lookahead_impl)?;
    Ok(())
}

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
    context
        .scope_mut()
        .get_mut("s")
        .map(|inp| *inp = Dynamic::from(to_restore + input_str.as_str()));
    let cu = context
        .scope()
        .get("chars_used")
        .ok_or_else(|| EvalAltResult::from("parser context not available"))?
        .as_int()?;
    context
        .scope_mut()
        .get_mut("chars_used")
        .map(|chars| *chars = Dynamic::from(cu - restore_len as i64));
    Ok(Dynamic::UNIT)
}

pub fn register_rewind(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["rewind", "$expr$"], true, rewind_impl)?;
    Ok(())
}

fn class_impl(
    context: &mut EvalContext,
    inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    let char_class = context.eval_expression_tree(&inputs[1])?.into_array()?;
    let mut chars = char_class
        .into_iter()
        .map(|c| c.into_string())
        .collect::<Result<Vec<_>, _>>()?;
    chars.sort_by(|a, b| b.len().cmp(&a.len()));
    let chars_dyn = chars.into_iter().map(|c| Dynamic::from(c)).collect();
    let var_name = inputs[0]
        .get_string_value()
        .ok_or_else(|| EvalAltResult::from("parser context not available"))?;
    context
        .scope_mut()
        .push(var_name, Dynamic::from_array(chars_dyn));
    Ok(Dynamic::UNIT)
}

pub fn register_class(engine: &mut Engine) -> Result<(), rhai::ParseError> {
    engine.register_custom_syntax(["charclass", "$ident$", "::", "$expr$"], true, class_impl)?;
    Ok(())
}
