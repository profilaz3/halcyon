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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Launcher {
    pub name: &'static str,
    pub command: &'static str,
    pub icon: &'static str,
}

impl Launcher {
    pub fn is_editor(self) -> bool {
        !matches!(self.name, "File manager" | "Terminal" | "Lazygit")
    }
}

/// Eligible editors plus the user's own unclassified command, which must be
/// explicitly chosen before Resume uses it as an editor.
pub fn editor_choices(installed: &[Launcher], usual: &str) -> Vec<(String, String)> {
    let mut choices: Vec<_> = installed
        .iter()
        .filter(|app| app.is_editor())
        .map(|app| (app.name.into(), app.command.into()))
        .collect();
    if !usual.is_empty() && !installed.iter().any(|app| app.command == usual) {
        choices.push((format!("Custom · {usual}"), usual.into()));
    }
    choices
}

pub fn resume_editor<'a>(
    installed: &[Launcher],
    usual: &'a str,
    saved: &'a str,
) -> Option<&'a str> {
    if saved.is_empty() {
        return installed
            .iter()
            .any(|app| app.is_editor() && app.command == usual)
            .then_some(usual);
    }
    editor_choices(installed, usual)
        .iter()
        .any(|(_, command)| command == saved)
        .then_some(saved)
}

pub const FILES: Launcher = Launcher {
    name: "File manager",
    command: "",
    icon: "folder-open-symbolic",
};

/// A folder-capable editor may expose a native or a Flatpak command. Prefer native
/// when both are installed and keep one choice per editor.
pub fn installed_launchers() -> Vec<Launcher> {
    use std::{env, os::unix::fs::PermissionsExt, path::Path};
    let path = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .collect::<Vec<_>>();
    let available = |name: &str| {
        path.iter().any(|dir| {
            dir.join(name)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    };
    let flatpak = available("flatpak");
    let user = dirs::data_dir().map(|dir| dir.join("flatpak/exports/share/applications"));
    let exported = |id: &str| {
        let file = format!("{id}.desktop");
        flatpak
            && (user.as_ref().is_some_and(|dir| dir.join(&file).is_file())
                || Path::new("/var/lib/flatpak/exports/share/applications")
                    .join(file)
                    .is_file())
    };
    launchers(available, exported)
}

const EDITORS: &[(&str, &str, &str, &str)] = &[
    (
        "VS Code",
        "code {path}",
        "com.visualstudio.code",
        "flatpak run com.visualstudio.code {path}",
    ),
    (
        "VSCodium",
        "codium {path}",
        "com.vscodium.codium",
        "flatpak run com.vscodium.codium {path}",
    ),
    (
        "Zed",
        "zed {path}",
        "dev.zed.Zed",
        "flatpak run dev.zed.Zed {path}",
    ),
    ("Cursor", "cursor {path}", "", ""),
    (
        "Sublime Text",
        "subl {path}",
        "com.sublimetext.three",
        "flatpak run com.sublimetext.three {path}",
    ),
    ("COSMIC Text Editor", "cosmic-edit {path}", "", ""),
];

// A hover hint must not probe PATH or expose arguments from a custom command.
pub fn launcher_name(command: &str) -> &'static str {
    match command {
        "" => FILES.name,
        "zeditor {path}" => "Zed",
        "cosmic-term --working-directory {path}" | "x-terminal-emulator" => "Terminal",
        "x-terminal-emulator -e nvim ." => "Neovim",
        "x-terminal-emulator -e lazygit" => "Lazygit",
        _ => EDITORS
            .iter()
            .find(|(_, native, _, packaged)| command == *native || command == *packaged)
            .map_or("Custom command", |entry| entry.0),
    }
}

fn launchers(available: impl Fn(&str) -> bool, exported: impl Fn(&str) -> bool) -> Vec<Launcher> {
    let mut result = vec![FILES];
    for &(name, native, bundle, packaged) in EDITORS {
        let command = if available(native.split_whitespace().next().unwrap()) {
            native
        } else if name == "Zed" && available("zeditor") {
            "zeditor {path}"
        } else if !bundle.is_empty() && exported(bundle) {
            packaged
        } else {
            continue;
        };
        result.push(Launcher {
            name,
            command,
            icon: "accessories-text-editor-symbolic",
        });
    }
    let terminal = if available("cosmic-term") {
        Some("cosmic-term --working-directory {path}")
    } else if available("x-terminal-emulator") {
        Some("x-terminal-emulator")
    } else {
        None
    };
    if let Some(command) = terminal {
        result.push(Launcher {
            name: "Terminal",
            command,
            icon: "utilities-terminal-symbolic",
        });
    }
    if available("x-terminal-emulator") {
        for (exe, name, command) in [
            ("nvim", "Neovim", "x-terminal-emulator -e nvim ."),
            ("lazygit", "Lazygit", "x-terminal-emulator -e lazygit"),
        ] {
            if available(exe) {
                result.push(Launcher {
                    name,
                    command,
                    icon: "utilities-terminal-symbolic",
                });
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offers_installed_launchers_once_and_keeps_terminal_apps_in_a_terminal() {
        let none = launchers(|_| false, |_| false);
        assert_eq!(none, [FILES]);
        let mixed = launchers(
            |exe| {
                matches!(
                    exe,
                    "code" | "zeditor" | "cosmic-term" | "x-terminal-emulator" | "nvim"
                )
            },
            |id| matches!(id, "com.visualstudio.code" | "com.vscodium.codium"),
        );
        assert_eq!(
            mixed.iter().map(|l| l.name).collect::<Vec<_>>(),
            [
                "File manager",
                "VS Code",
                "VSCodium",
                "Zed",
                "Terminal",
                "Neovim"
            ]
        );
        for choice in &mixed {
            assert_eq!(launcher_name(choice.command), choice.name);
        }
        assert_eq!(launcher_name("my-tool --private-option {path}"), "Custom command");
        for (choice, wanted) in mixed.iter().skip(1).zip([
            "code",
            "flatpak",
            "zeditor",
            "cosmic-term",
            "x-terminal-emulator",
        ]) {
            assert_eq!(arguments(choice.command, "/a b").unwrap().0, wanted);
        }
        assert!(
            launchers(|exe| exe == "lazygit", |_| false)
                .iter()
                .all(|l| l.name != "Lazygit")
        );
    }

    #[test]
    fn resume_work_follows_an_editor_and_asks_before_using_other_commands() {
        let installed = launchers(|name| matches!(name, "code" | "cosmic-term"), |_| false);
        let editor = "code {path}";
        assert_eq!(resume_editor(&installed, editor, ""), Some(editor));
        for usual in ["", "cosmic-term --working-directory {path}", "my-editor {path}"] {
            assert_eq!(resume_editor(&installed, usual, ""), None);
            assert_eq!(resume_editor(&installed, usual, editor), Some(editor));
        }
        assert_eq!(resume_editor(&installed, "", "removed-editor {path}"), None);
        assert_eq!(resume_editor(&installed, "my-editor {path}", "my-editor {path}"), Some("my-editor {path}"));
    }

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
