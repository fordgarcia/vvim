// SPDX-License-Identifier: GPL-3.0-or-later
//! Key presses: VVIM's binds (`settings::Bind`) by modifier string + key name, and
//! everything else in Neovim's `<…>` notation.

use gtk4::gdk;

/// `alt+ctrl+shift`, in `settings::normal_mods` order.
pub fn mods(state: gdk::ModifierType) -> String {
    let mut parts = Vec::new();
    for (mask, name) in [(gdk::ModifierType::ALT_MASK, "alt"), (gdk::ModifierType::CONTROL_MASK, "ctrl"), (gdk::ModifierType::SHIFT_MASK, "shift"), (gdk::ModifierType::SUPER_MASK, "super")] {
        if state.contains(mask) {
            parts.push(name);
        }
    }
    parts.join("+")
}

/// GDK's key name, lower case (`Return` → `return`, `P` → `p`).
pub fn name(key: gdk::Key) -> String {
    key.name().map(|n| n.to_lowercase()).unwrap_or_default()
}

/// F1…F35 (GDK names `f1`…): VVIM's when bound, even without a modifier.
pub fn is_function(name: &str) -> bool {
    name.len() > 1 && name.starts_with('f') && name[1..].parse::<u8>().is_ok()
}

pub fn nvim(key: gdk::Key, state: gdk::ModifierType) -> Option<String> {
    let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
    let alt = state.contains(gdk::ModifierType::ALT_MASK);
    let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
    let special = match key {
        gdk::Key::Return | gdk::Key::KP_Enter => Some("CR".to_string()),
        gdk::Key::Escape => Some("Esc".into()),
        gdk::Key::BackSpace => Some("BS".into()),
        gdk::Key::Tab => Some("Tab".into()),
        gdk::Key::ISO_Left_Tab => Some("S-Tab".into()),
        gdk::Key::Delete | gdk::Key::KP_Delete => Some("Del".into()),
        gdk::Key::Insert => Some("Insert".into()),
        gdk::Key::Left | gdk::Key::KP_Left => Some("Left".into()),
        gdk::Key::Right | gdk::Key::KP_Right => Some("Right".into()),
        gdk::Key::Up | gdk::Key::KP_Up => Some("Up".into()),
        gdk::Key::Down | gdk::Key::KP_Down => Some("Down".into()),
        gdk::Key::Home | gdk::Key::KP_Home => Some("Home".into()),
        gdk::Key::End | gdk::Key::KP_End => Some("End".into()),
        gdk::Key::Page_Up => Some("PageUp".into()),
        gdk::Key::Page_Down => Some("PageDown".into()),
        _ => key.name().filter(|n| n.len() <= 3 && n.starts_with('F') && n[1..].parse::<u8>().is_ok_and(|f| (1..=12).contains(&f))).map(|n| n.to_string()),
    };
    let mut prefix = String::new();
    if ctrl {
        prefix.push_str("C-");
    }
    if alt {
        prefix.push_str("M-");
    }
    if let Some(name) = special {
        if shift && !name.starts_with("S-") {
            prefix.push_str("S-");
        }
        return Some(format!("<{prefix}{name}>"));
    }
    let c = key.to_unicode().filter(|c| !c.is_control())?;
    let text = match c {
        '<' => "lt".to_string(),
        '\\' if !prefix.is_empty() => "Bslash".to_string(),
        ' ' if !prefix.is_empty() => "Space".to_string(),
        c => c.to_string(),
    };
    Some(if prefix.is_empty() && c != '<' { text } else { format!("<{prefix}{text}>") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_use_neovim_notation() {
        let none = gdk::ModifierType::empty();
        assert_eq!(nvim(gdk::Key::a, none).as_deref(), Some("a"));
        assert_eq!(nvim(gdk::Key::A, gdk::ModifierType::SHIFT_MASK).as_deref(), Some("A"));
        assert_eq!(nvim(gdk::Key::less, none).as_deref(), Some("<lt>"));
        assert_eq!(nvim(gdk::Key::Return, none).as_deref(), Some("<CR>"));
        assert_eq!(nvim(gdk::Key::v, gdk::ModifierType::CONTROL_MASK).as_deref(), Some("<C-v>"));
        assert_eq!(nvim(gdk::Key::Left, gdk::ModifierType::SHIFT_MASK).as_deref(), Some("<S-Left>"));
        assert_eq!(nvim(gdk::Key::space, gdk::ModifierType::CONTROL_MASK).as_deref(), Some("<C-Space>"));
        assert_eq!(nvim(gdk::Key::F5, none).as_deref(), Some("<F5>"));
        assert_eq!(nvim(gdk::Key::Shift_L, gdk::ModifierType::SHIFT_MASK), None, "a modifier alone sends nothing");
    }

    #[test]
    fn bind_names_match_the_settings_form() {
        assert_eq!(mods(gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::ALT_MASK), "alt+shift");
        assert_eq!(name(gdk::Key::Return), "return");
        assert_eq!(name(gdk::Key::equal), "equal");
    }
}
