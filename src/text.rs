// Made by Kushagra
//! What happens between the recognizer and the cursor. By default: nothing but the trailing space.
use crate::config::Text;

pub fn process(raw: &str, c: &Text) -> String {
    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return s;
    }
    if !c.ellipsis && s.ends_with("...") {
        s.truncate(s.len() - 2);
    }
    if !c.punctuation {
        // Keep marks that sit inside a word or number (don't, 3.5, e-mail).
        let ch: Vec<char> = s.chars().collect();
        s = ch.iter().enumerate()
            .filter(|&(i, x)| !".,!?;:\"…".contains(*x) || (i > 0 && i + 1 < ch.len() && ch[i - 1].is_alphanumeric() && ch[i + 1].is_alphanumeric()))
            .map(|(_, x)| *x)
            .collect();
    }
    if !c.capitals {
        s = s.to_lowercase();
    }
    for r in &c.replacements {
        s = replace_words(&s, &r.from, &r.to.replace("\\n", "\n"));
    }
    if c.trailing_space && !s.ends_with('\n') {
        s.push(' ');
    }
    s
}

/// Case-insensitive, whole-word replacement.
fn replace_words(s: &str, from: &str, to: &str) -> String {
    let f: Vec<char> = from.trim().chars().collect();
    if f.is_empty() {
        return s.to_string();
    }
    let h: Vec<char> = s.chars().collect();
    let same = |a: char, b: char| a.to_lowercase().eq(b.to_lowercase());
    let (mut out, mut i) = (String::new(), 0);
    while i < h.len() {
        let end = i + f.len();
        if end <= h.len()
            && h[i..end].iter().zip(&f).all(|(a, b)| same(*a, *b))
            && (i == 0 || !h[i - 1].is_alphanumeric())
            && (end == h.len() || !h[end].is_alphanumeric())
        {
            out.push_str(to);
            i = end;
        } else {
            out.push(h[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Replacement;
    #[test]
    fn verbatim_by_default() {
        let c = Text::default();
        assert_eq!(process(" um, I I don't know. ", &c), "um, I I don't know. ");
        assert_eq!(process("  ", &c), "");
    }
    #[test]
    fn trailing_ellipsis() {
        let mut c = Text { trailing_space: false, ..Default::default() };
        assert_eq!(process("Send it now...", &c), "Send it now.");
        c.ellipsis = true;
        assert_eq!(process("Send it now...", &c), "Send it now...");
    }
    #[test]
    fn options() {
        let mut c = Text { punctuation: false, capitals: false, trailing_space: false, ..Default::default() };
        assert_eq!(process("Hello, it's 3.5.", &c), "hello it's 3.5");
        c.replacements = vec![Replacement { from: "new line".into(), to: "\\n".into() }, Replacement { from: "cat".into(), to: "dog".into() }];
        assert_eq!(process("Cat concatenate new line", &c), "dog concatenate \n");
    }
}
