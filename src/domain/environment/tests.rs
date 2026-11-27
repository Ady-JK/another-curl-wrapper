use super::*;

fn env(values: &[(&str, &str)]) -> Environment {
    Environment {
        name: "Local".into(),
        variables: values
            .iter()
            .map(|(name, value)| Variable {
                name: (*name).into(),
                value: (*value).into(),
                secret: false,
            })
            .collect(),
    }
}

#[test]
fn resolves_nested_values_repeated_references_and_unicode() {
    let environment = env(&[
        ("host", "127.0.0.1"),
        ("base_url", "http://{{host}}:8080"),
        ("name", "☕"),
    ]);
    let resolver = Resolver::new(Some(&environment)).unwrap();
    assert_eq!(
        resolver
            .render("{{base_url}}/echo?a={{name}}&b={{name}}")
            .unwrap(),
        "http://127.0.0.1:8080/echo?a=☕&b=☕"
    );
    assert_eq!(
        resolver.render(r#"{"literal": true}"#).unwrap(),
        r#"{"literal": true}"#
    );
    assert_eq!(resolver.render(r"\{{name}}").unwrap(), "{{name}}");
}

#[test]
fn missing_variables_bad_templates_and_cycles_fail_without_exposing_values() {
    let environment = env(&[
        ("a", "{{b}}"),
        ("b", "{{a}}"),
        ("bad", "PRIVATE_VALUE {{missing}}"),
    ]);
    let resolver = Resolver::new(Some(&environment)).unwrap();
    for text in [
        "{{a}}",
        "{{missing}}",
        "{{bad}}",
        "{{invalid name}}",
        "{{a",
        "{{}}",
    ] {
        let error = resolver.render(text).expect_err("must refuse");
        assert!(!error.contains("PRIVATE_VALUE"));
    }
}

#[test]
fn rejects_duplicate_invalid_names_and_blank_environment_names() {
    for environment in [
        env(&[("a", "1"), ("a", "2")]),
        env(&[("bad name", "1")]),
        env(&[("1name", "1")]),
        Environment::default(),
    ] {
        assert!(validate_environment(&environment).is_err());
    }
    assert!(validate_environment(&env(&[("api.base-url", "okay")])).is_ok());
}

#[test]
fn empty_secrets_block_usage_but_unused_secrets_do_not_block_other_values() {
    let mut environment = env(&[("token", ""), ("empty", ""), ("base", "http://127.0.0.1")]);
    environment.variables[0].secret = true;
    let resolver = Resolver::new(Some(&environment)).unwrap();
    assert!(resolver.render("Bearer {{token}}").is_err());
    assert_eq!(
        resolver.render("{{empty}}{{base}}").unwrap(),
        "http://127.0.0.1"
    );
    assert!(!format!("{:?}", env(&[("value", "PRIVATE_VALUE")])).contains("PRIVATE_VALUE"));
}

#[test]
fn no_environment_preserves_ordinary_text_and_refuses_unresolved_variables() {
    let resolver = Resolver::new(None).unwrap();
    assert_eq!(
        resolver.render("http://127.0.0.1/ok").unwrap(),
        "http://127.0.0.1/ok"
    );
    assert!(resolver.render("{{base_url}}/ok").is_err());
    let ordinary_large_body = "x".repeat(1024 * 1024 + 1);
    assert_eq!(
        resolver.render(&ordinary_large_body).unwrap(),
        ordinary_large_body
    );
}

#[test]
fn bounds_recursive_expansion() {
    let mut environment = env(&[("x0", "1234567890")]);
    for i in 1..25 {
        environment.variables.push(Variable {
            name: format!("x{i}"),
            value: format!("{{{{x{}}}}}{{{{x{}}}}}", i - 1, i - 1),
            secret: false,
        });
    }
    assert!(
        Resolver::new(Some(&environment))
            .unwrap()
            .render("{{x24}}")
            .is_err()
    );
}
