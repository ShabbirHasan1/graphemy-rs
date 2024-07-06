use rhai::{Dynamic, Engine, EvalAltResult, EvalContext, Expression, Position};

fn parser_decl(
    context: &mut EvalContext,
    _inputs: &[Expression],
) -> Result<Dynamic, Box<EvalAltResult>> {
    context.scope_mut().push("chars_used", 0_i64);
    let input_str = context
        .scope()
        .get("s")
        .ok_or_else(|| EvalAltResult::ErrorVariableNotFound("s".to_string(), Position::NONE))?
        .clone()
        .into_string()?;
    context.scope_mut().push("s_int", input_str);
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
        .get("s_int")
        .ok_or_else(|| EvalAltResult::ErrorVariableNotFound("s".to_string(), Position::NONE))?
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
                .ok_or_else(|| {
                    EvalAltResult::ErrorVariableNotFound("chars_used".to_string(), Position::NONE)
                })?
                .as_int()?;
            context
                .scope_mut()
                .get_mut("chars_used")
                .map(|chars| *chars = Dynamic::from(cu + ch.len() as i64));
            context
                .scope_mut()
                .get_mut("s_int")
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
