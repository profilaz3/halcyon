//! User-configured launcher for a click on a local checkout.
pub fn arguments(template: &str, path: &str) -> Result<(String, Vec<String>), String> {
    if template.chars().any(char::is_control) {
        return Err("Enter the command on one line.".into());
    }
    let mut words = shlex::split(template)
        .ok_or("Close the quotes in the command.")?
        .into_iter();
    let program = words
        .next()
        .filter(|s| !s.is_empty() && !s.contains("{path}"))
        .ok_or("Start with the name of an application.")?;
    let args = words
        .map(|arg| {
            if arg == "{path}" {
                Ok(path.to_owned())
            } else if arg.contains("{path}") {
                Err("Use {path} as a separate argument.".to_owned())
            } else {
                Ok(arg)
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((program, args))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_checkout_and_quoted_arguments() {
        let path = "/tmp/project A; $(example)";
        assert_eq!(
            arguments("code --profile 'My tools' {path}", path).unwrap(),
            (
                "code".into(),
                vec!["--profile".into(), "My tools".into(), path.into()]
            )
        );
        assert_eq!(arguments("lazygit", path).unwrap().1, Vec::<String>::new());
        for invalid in [
            "",
            "''",
            "{path}",
            "code '{path}",
            "code prefix{path}",
            "a\nb",
        ] {
            assert!(arguments(invalid, path).is_err(), "{invalid}");
        }
    }
}
