// Made by Kushagra
//! Key names and the push-to-talk state machine (no OS calls, so it can be tested).

pub fn name(vk: u32) -> String {
    let s = match vk {
        0x04 => "Middle Mouse", 0x05 => "Mouse Back", 0x06 => "Mouse Forward",
        0x08 => "Backspace", 0x09 => "Tab", 0x0D => "Enter", 0x13 => "Pause", 0x14 => "Caps Lock",
        0x1B => "Esc", 0x20 => "Space", 0x21 => "Page Up", 0x22 => "Page Down", 0x23 => "End",
        0x24 => "Home", 0x25 => "Left", 0x26 => "Up", 0x27 => "Right", 0x28 => "Down",
        0x2C => "Print Screen", 0x2D => "Insert", 0x2E => "Delete", 0x5B => "Left Win",
        0x5C => "Right Win", 0x5D => "Menu", 0x90 => "Num Lock", 0x91 => "Scroll Lock",
        0xA0 => "Left Shift", 0xA1 => "Right Shift", 0xA2 => "Left Ctrl", 0xA3 => "Right Ctrl",
        0xA4 => "Left Alt", 0xA5 => "Right Alt", 0xBA => ";", 0xBB => "=", 0xBC => ",", 0xBD => "-",
        0xBE => ".", 0xBF => "/", 0xC0 => "`", 0xDB => "[", 0xDC => "\\", 0xDD => "]", 0xDE => "'",
        0x30..=0x39 | 0x41..=0x5A => return char::from(vk as u8).to_string(),
        0x60..=0x69 => return format!("Num {}", vk - 0x60),
        0x70..=0x87 => return format!("F{}", vk - 0x6F),
        _ => return format!("Key 0x{vk:02X}"),
    };
    s.to_string()
}

pub fn combo(keys: &[u32]) -> String {
    keys.iter().map(|&k| name(k)).collect::<Vec<_>>().join(" + ")
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Edge {
    None,
    Pressed,
    Released,
}

#[derive(Default)]
pub struct Combo {
    down: Vec<u32>,
    swallowed: Vec<u32>,
    active: bool,
}

impl Combo {
    /// Feed one key event; returns the edge and whether to hide the event from other apps.
    pub fn event(&mut self, keys: &[u32], vk: u32, is_down: bool, swallow: bool) -> (Edge, bool) {
        if !keys.contains(&vk) {
            return (Edge::None, false);
        }
        if is_down {
            if self.down.contains(&vk) {
                return (Edge::None, self.swallowed.contains(&vk)); // auto-repeat
            }
            self.down.push(vk);
            if !self.active && keys.iter().all(|k| self.down.contains(k)) {
                self.active = true;
                if swallow {
                    self.swallowed.push(vk);
                }
                return (Edge::Pressed, swallow);
            }
            (Edge::None, false)
        } else {
            self.down.retain(|&k| k != vk);
            let hide = self.swallowed.contains(&vk);
            self.swallowed.retain(|&k| k != vk);
            if self.active {
                self.active = false;
                return (Edge::Released, hide);
            }
            (Edge::None, hide)
        }
    }

    pub fn reset(&mut self) {
        *self = Combo::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn single_and_combo() {
        let mut c = Combo::default();
        assert_eq!(c.event(&[0xA3], 0xA3, true, true), (Edge::Pressed, true));
        assert_eq!(c.event(&[0xA3], 0xA3, true, true), (Edge::None, true));
        assert_eq!(c.event(&[0xA3], 0x41, true, true), (Edge::None, false));
        assert_eq!(c.event(&[0xA3], 0xA3, false, true), (Edge::Released, true));
        let k = [0xA2, 0x20];
        assert_eq!(c.event(&k, 0xA2, true, true), (Edge::None, false));
        assert_eq!(c.event(&k, 0x20, true, true), (Edge::Pressed, true));
        assert_eq!(c.event(&k, 0xA2, false, true), (Edge::Released, false));
        assert_eq!(c.event(&k, 0x20, false, true), (Edge::None, true));
    }
}
