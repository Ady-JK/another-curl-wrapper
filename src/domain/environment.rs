//! Named request variables. Values remain literal until a request is built.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
    pub name: String,
    pub variables: Vec<Variable>,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub secret: bool,
}

impl std::fmt::Debug for Variable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Variable")
            .field("name", &self.name)
            .field("value", &"<hidden>")
            .field("secret", &self.secret)
            .finish()
    }
}

pub struct Resolver<'a> {
    variables: std::collections::BTreeMap<&'a str, &'a Variable>,
}

impl<'a> Resolver<'a> {
    pub fn new(environment: Option<&'a Environment>) -> Result<Self, String> {
        if let Some(environment) = environment {
            validate_environment(environment)?;
        }
        Ok(Self {
            variables: environment
                .into_iter()
                .flat_map(|e| &e.variables)
                .map(|v| (v.name.as_str(), v))
                .collect(),
        })
    }

    pub fn render(&self, text: &str) -> Result<String, String> {
        if !text.contains("{{") {
            return Ok(text.to_owned());
        }
        self.expand(text, &mut Vec::new(), &mut 4096)
    }

    fn expand(
        &self,
        mut text: &str,
        stack: &mut Vec<String>,
        budget: &mut usize,
    ) -> Result<String, String> {
        let mut output = String::new();
        while let Some(open) = text.find("{{") {
            let before = &text[..open];
            text = &text[open + 2..];
            if let Some(literal) = before.strip_suffix('\\') {
                append(&mut output, literal)?;
                append(&mut output, "{{")?;
                continue;
            }
            append(&mut output, before)?;
            let close = text
                .find("}}")
                .ok_or("Unclosed variable reference. Use {{name}}.")?;
            let name = text[..close].trim();
            if !valid_variable_name(name) {
                return Err("Variable references must use a valid name inside {{ }}.".into());
            }
            if *budget == 0 || stack.len() >= 32 {
                return Err("Variable expansion is too complex.".into());
            }
            *budget -= 1;
            if stack.iter().any(|n| n == name) {
                return Err("Variable references form a cycle.".into());
            }
            let variable = self.variables.get(name).ok_or_else(|| {
                format!("Undefined variable: {name}. Choose an environment or define the value.")
            })?;
            if variable.secret && variable.value.is_empty() {
                return Err(format!(
                    "Secret variable {name} needs a value for this session."
                ));
            }
            stack.push(name.to_owned());
            let expanded = self.expand(&variable.value, stack, budget)?;
            stack.pop();
            append(&mut output, &expanded)?;
            text = &text[close + 2..];
        }
        append(&mut output, text)?;
        Ok(output)
    }
}

fn append(output: &mut String, text: &str) -> Result<(), String> {
    if output.len().saturating_add(text.len()) > 1024 * 1024 {
        return Err("Expanded text exceeds the 1 MiB limit.".into());
    }
    output.push_str(text);
    Ok(())
}

pub fn valid_variable_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 128
        && bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

/// Returns the variable name only for a complete reference, never literal text.
pub fn variable_reference(text: &str) -> Option<&str> {
    let name = text.trim().strip_prefix("{{")?.strip_suffix("}}")?.trim();
    valid_variable_name(name).then_some(name)
}

pub fn validate_environment(environment: &Environment) -> Result<(), String> {
    if environment.name.trim().is_empty() || environment.name.len() > 80 {
        return Err("Environment names must contain 1–80 bytes.".into());
    }
    if environment.variables.len() > 256 {
        return Err("An environment can contain at most 256 variables.".into());
    }
    let mut names = std::collections::BTreeSet::new();
    for variable in &environment.variables {
        if !valid_variable_name(&variable.name) {
            return Err("Variable names must start with a letter or underscore and contain only letters, digits, dots, hyphens or underscores.".into());
        }
        if !names.insert(&variable.name) {
            return Err("Variable names must be unique within an environment.".into());
        }
        if variable.value.len() > 64 * 1024 {
            return Err("A variable value is limited to 64 KiB.".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
