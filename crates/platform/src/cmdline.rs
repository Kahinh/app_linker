//! Ligne de commande Windows : citation des arguments selon les règles de `CommandLineToArgvW`.

/// Construit la ligne de commande `"exe" arg1 "arg 2"…` passée à `CreateProcessW`.
#[must_use]
pub fn build(exe: &str, args: &[String]) -> String {
    let mut line = format!("\"{exe}\"");
    for arg in args {
        line.push(' ');
        quote_into(&mut line, arg);
    }
    line
}

/// Découpe des arguments (ceux d'un raccourci, par exemple) selon les règles de `CommandLineToArgvW`.
#[must_use]
pub fn split(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let mut count = 1;
                while chars.next_if_eq(&'\\').is_some() {
                    count += 1;
                }
                if chars.peek() == Some(&'"') {
                    current.extend(std::iter::repeat_n('\\', count / 2));
                    if count % 2 == 1 {
                        chars.next();
                        current.push('"');
                    }
                } else {
                    current.extend(std::iter::repeat_n('\\', count));
                }
                started = true;
            }
            // `""` dans une partie citée : un guillemet littéral.
            '"' if quoted && chars.next_if_eq(&'"').is_some() => current.push('"'),
            '"' => {
                quoted = !quoted;
                started = true;
            }
            ' ' | '\t' if !quoted => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            _ => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    args
}

/// Ajoute `arg` en le citant si nécessaire : les `\` ne sont doublés que devant un `"`.
fn quote_into(out: &mut String, arg: &str) {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\u{b}', '"']) {
        out.push_str(arg);
        return;
    }
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(args: &[&str]) -> String {
        let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        build(r"C:\Program Files\App\app.exe", &args)
    }

    #[test]
    fn plain_arguments_are_left_alone() {
        assert_eq!(
            line(&["--processStart", "Discord.exe"]),
            r#""C:\Program Files\App\app.exe" --processStart Discord.exe"#
        );
    }

    #[test]
    fn spaces_quotes_and_backslashes() {
        assert_eq!(line(&["a b"]), r#""C:\Program Files\App\app.exe" "a b""#);
        assert_eq!(line(&[""]), r#""C:\Program Files\App\app.exe" """#);
        assert_eq!(
            line(&[r#"say "hi""#]),
            r#""C:\Program Files\App\app.exe" "say \"hi\"""#
        );
        assert_eq!(
            line(&[r"C:\dir with space\"]),
            r#""C:\Program Files\App\app.exe" "C:\dir with space\\""#
        );
        assert_eq!(
            line(&[r"C:\no\space"]),
            r#""C:\Program Files\App\app.exe" C:\no\space"#
        );
    }

    #[test]
    fn split_reverses_build() {
        let cases: [&[&str]; 6] = [
            &["--processStart", "Discord.exe"],
            &["a b", "", "c"],
            &[r#"say "hi""#],
            &[r"C:\dir with space\"],
            &[r"C:\no\space", r"\\server\share"],
            &[r#"x\"y"#],
        ];
        for case in cases {
            let args: Vec<String> = case.iter().map(|s| (*s).to_owned()).collect();
            let line = build("app.exe", &args);
            let rest = line.trim_start_matches(r#""app.exe" "#);
            assert_eq!(split(rest), args, "{line}");
        }
    }

    #[test]
    fn split_follows_windows_rules() {
        assert_eq!(split("  -P   travail "), ["-P", "travail"]);
        assert_eq!(split(r#""a ""b"" c""#), [r#"a "b" c"#]);
        assert_eq!(split(r"a\b c\\"), [r"a\b", r"c\\"]);
        assert!(split("").is_empty());
    }
}
