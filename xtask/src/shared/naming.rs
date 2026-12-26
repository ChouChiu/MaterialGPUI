//! Identifier conversion from Kotlin CamelCase to Rust conventions

/// Split CamelCase into words, keeping acronyms and trailing digits together
/// (`ButtonXSmall` -> `Button X Small`, `Level0` -> `Level0`)
fn words(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let next = chars.get(i + 1).copied();
        let boundary = c.is_ascii_uppercase()
            && prev.is_some_and(|p| {
                p.is_ascii_lowercase() || p.is_ascii_digit() || (p.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase()))
            });
        if boundary && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn snake(name: &str) -> String {
    words(name).iter().map(|w| w.to_ascii_lowercase()).collect::<Vec<_>>().join("_")
}

pub fn screaming(name: &str) -> String {
    words(name).iter().map(|w| w.to_ascii_uppercase()).collect::<Vec<_>>().join("_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_token_names() {
        assert_eq!(snake("ButtonXSmall"), "button_x_small");
        assert_eq!(snake("FabMenuBaseline"), "fab_menu_baseline");
        assert_eq!(screaming("ContainerHeight"), "CONTAINER_HEIGHT");
        assert_eq!(screaming("Level0"), "LEVEL0");
        assert_eq!(screaming("IconLabelSpace"), "ICON_LABEL_SPACE");
        assert_eq!(snake("XLargeIconButton"), "x_large_icon_button");
    }
}
