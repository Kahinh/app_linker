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
}
