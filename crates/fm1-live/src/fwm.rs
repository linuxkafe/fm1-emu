//! The firmware menu, as a pure state machine: rows, filter, selection, favorites,
//! scrolling, hit-testing. No I/O — `main` owns the catalog and the favorites file.

/// Rows visible at once in the enlarged on-screen firmware menu.
pub const VISIBLE: usize = 12;

/// On-screen search keyboard geometry, in panel pixels relative to `fw_menu_region()`.
/// 3 rows x 16 cells, so the Deck's touchscreen can search without a physical keyboard.
pub const KEY_X: usize = 28;
pub const KEY_Y: usize = 660;
pub const KEY_COLS: usize = 16;
pub const KEY_ROWS: usize = 3;
pub const KEY_W: usize = 65;
pub const KEY_H: usize = 26;
pub const KEY_GAP: usize = 4;
pub const KEY_PITCH: usize = KEY_W + KEY_GAP;

const KEY_ROW_0: &str = "ABCDEFGHIJKLM";
const KEY_ROW_1: &str = "NOPQRSTUVWXYZ";
const KEY_ROW_2: &str = "0123456789-_.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKey {
    Char(char),
    Backspace,
    Clear,
}

/// Hit-test the on-screen search keyboard. `x`/`y` are panel pixels, `mx`/`my`
/// the top-left of the menu card.
pub fn search_key_at(x: usize, y: usize, mx: usize, my: usize) -> Option<SearchKey> {
    let (x, y) = (x.checked_sub(mx + KEY_X)?, y.checked_sub(my + KEY_Y)?);
    let row = y / KEY_PITCH;
    if row >= KEY_ROWS || y % KEY_PITCH >= KEY_H {
        return None;
    }
    let col = x / KEY_PITCH;
    if col >= KEY_COLS || x % KEY_PITCH >= KEY_W {
        return None;
    }
    match row {
        0 | 1 if col >= 1 && col <= 13 => {
            let keys = if row == 0 { KEY_ROW_0 } else { KEY_ROW_1 };
            keys.chars().nth(col - 1).map(SearchKey::Char)
        }
        _ if row == 2 && col < KEY_ROW_2.len() => {
            KEY_ROW_2.chars().nth(col).map(SearchKey::Char)
        }
        _ if row == 2 && col < 15 => Some(SearchKey::Backspace),
        _ if row == 2 => Some(SearchKey::Clear),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    /// "name version" (or just the id, when the catalog has no name)
    pub label: String,
    pub fav: bool,
    /// the package is on disk
    pub local: bool,
    /// this is what is running now
    pub current: bool,
}

pub struct FwMenu {
    /// The rows in order: favorites first (in the order they were starred), then
    /// the rest by name. Filtered when `filter` is non-empty.
    rows: Vec<Row>,
    /// Unfiltered, the order the filter restores to
    base: Vec<Row>,
    sel: usize,
    top: usize,
    filter: String,
    favs: Vec<String>,
}

impl FwMenu {
    /// `entries`: (id, name, version) from the catalog; `local`: ids whose package
    /// is on disk; `favs`: starred ids (in the order to show them); `current`:
    /// the id running now (marked, and shown first among the non-favorites).
    pub fn new(
        entries: Vec<(String, String, String)>,
        local: &[String],
        favs: Vec<String>,
        current: Option<String>,
    ) -> Self {
        let rows = entries
            .into_iter()
            .map(|(id, name, ver)| {
                let label = if name.is_empty() {
                    ver.clone()
                } else if ver.is_empty() {
                    name.clone()
                } else {
                    format!("{name} {ver}")
                };
                Row {
                    id: id.clone(),
                    label,
                    fav: favs.contains(&id),
                    local: local.contains(&id),
                    current: current.as_deref() == Some(id.as_str()),
                }
            })
            .collect::<Vec<_>>();
        let mut base = rows;
        base.sort_by(|a, b| {
            (b.fav, b.current)
                .cmp(&(a.fav, a.current))
                .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
        });
        FwMenu {
            rows: base.clone(),
            base,
            sel: 0,
            top: 0,
            filter: String::new(),
            favs,
        }
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub fn sel(&self) -> usize {
        self.sel
    }
    pub fn top(&self) -> usize {
        self.top
    }
    pub fn filter(&self) -> &str {
        &self.filter
    }
    pub fn favs(&self) -> &[String] {
        &self.favs
    }

    /// The running row, if any (the selection starts there).
    fn current_index(&self) -> Option<usize> {
        self.rows.iter().position(|r| r.current)
    }

    /// One step (keyboard / D-pad): `delta` in rows.
    pub fn move_sel(&mut self, delta: i32, visible: usize) {
        if self.rows.is_empty() {
            return;
        }
        let n = self.rows.len() as i32;
        self.sel = ((self.sel as i32 + delta).rem_euclid(n)) as usize;
        self.keep_visible(visible);
    }

    /// A wheel notch / drag step: `delta` visible rows at a time.
    pub fn page(&mut self, delta: i32, visible: usize) {
        if self.rows.is_empty() {
            return;
        }
        let n = self.rows.len() as i32;
        self.sel = ((self.sel as i32 + delta * visible as i32).rem_euclid(n)) as usize;
        self.keep_visible(visible);
    }

    fn keep_visible(&mut self, visible: usize) {
        let vis = visible.max(1);
        if self.sel >= self.top + vis {
            self.top = self.sel + 1 - vis;
        }
        if self.sel < self.top {
            self.top = self.sel;
        }
    }

    pub fn sel_id(&self) -> Option<&str> {
        self.rows.get(self.sel).map(|r| r.id.as_str())
    }

    /// A typed character filters the list (id or name, case-blind); the selection
    /// stays on the same firmware if it survived, otherwise jumps to the first hit.
    pub fn filter_char(&mut self, c: char) {
        if !c.is_alphanumeric() && !matches!(c, ' ' | '-' | '_' | '.') {
            return;
        }
        self.filter.push(c.to_ascii_lowercase());
        self.apply_filter();
    }

    pub fn filter_back(&mut self) {
        if self.filter.pop().is_none() {
            return;
        }
        self.apply_filter();
    }

    pub fn filter_clear(&mut self) {
        if self.filter.is_empty() {
            return;
        }
        self.filter.clear();
        self.apply_filter();
    }

    fn apply_filter(&mut self) {
        let f = self.filter.clone();
        let before = self.sel_id().map(|s| s.to_string());
        self.rows = if f.is_empty() {
            self.base.clone()
        } else {
            self.base
                .iter()
                .filter(|r| r.id.to_lowercase().contains(&f) || r.label.to_lowercase().contains(&f))
                .cloned()
                .collect()
        };
        // stay on the same firmware if it survived the filter
        match before.and_then(|id| self.rows.iter().position(|r| r.id == id)) {
            Some(i) => self.sel = i,
            None => {
                self.sel = 0;
            }
        }
        self.top = 0;
        self.keep_visible(VISIBLE);
    }

    /// Star / unstar the selected row; the new favorites list (to persist).
    pub fn toggle_fav(&mut self) -> Option<Vec<String>> {
        let r = self.rows.get_mut(self.sel)?;
        r.fav = !r.fav;
        if r.fav {
            if !self.favs.contains(&r.id) {
                self.favs.push(r.id.clone());
            }
        } else {
            self.favs.retain(|f| f != &r.id);
        }
        // the starred list shows first: re-derive the base and keep the row under
        // the finger
        let id = r.id.clone();
        let entries: Vec<(String, String, String)> = self
            .base
            .iter()
            .map(|r| {
                let mut name = r.label.clone();
                let mut ver = String::new();
                if let Some(sp) = r.label.rfind(' ') {
                    name = r.label[..sp].to_string();
                    ver = r.label[sp + 1..].to_string();
                }
                (r.id.clone(), name, ver)
            })
            .collect();
        let local: Vec<String> = self
            .base
            .iter()
            .filter(|r| r.local)
            .map(|r| r.id.clone())
            .collect();
        let cur = self.base.iter().find(|r| r.current).map(|r| r.id.clone());
        let mut m = FwMenu::new(entries, &local, self.favs.clone(), cur);
        m.filter = self.filter.clone();
        m.apply_filter();
        if let Some(i) = m.rows.iter().position(|r| r.id == id) {
            m.sel = i;
        }
        *self = m;
        Some(self.favs.clone())
    }

    /// A tap at `rel` rows below the row region's top (the caller divides the
    /// pixel): which row, and whether it hit the star column (`star_x` pixels
    /// wide, left of the rows).
    pub fn tap(&mut self, rel_row: f32, top_row: usize) -> Option<usize> {
        let i = top_row + rel_row.floor() as usize;
        if i < self.rows.len() {
            self.sel = i;
            Some(i)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat() -> Vec<(String, String, String)> {
        [
            (
                "adrift".to_string(),
                "Adrift".to_string(),
                "0.3".to_string(),
            ),
            (
                "felucca".to_string(),
                "M-VAVE's Felucca".to_string(),
                "1.8.5".to_string(),
            ),
            ("moss".to_string(), "Moss".to_string(), "2.0".to_string()),
        ]
        .to_vec()
    }

    #[test]
    fn the_running_firmware_comes_first_among_the_rest() {
        let m = FwMenu::new(cat(), &[], vec!["moss".into()], Some("felucca".into()));
        let ids: Vec<&str> = m.rows().iter().map(|r| r.id.as_str()).collect();
        assert_eq!(
            ids,
            ["moss", "felucca", "adrift"],
            "favorite first, then the current, then the rest by name"
        );
    }

    #[test]
    fn a_favorite_and_the_current_can_be_the_same_row() {
        let m = FwMenu::new(cat(), &[], vec!["felucca".into()], Some("felucca".into()));
        assert!(m.rows()[0].fav && m.rows()[0].current);
        assert_eq!(m.rows().len(), 3, "the other two still follow");
    }

    #[test]
    fn the_filter_keeps_what_matches_and_the_selection_survives_it() {
        let mut m = FwMenu::new(cat(), &[], vec![], Some("felucca".into()));
        m.move_sel(1, 12); // on "adrift"? no: rows = [felucca(current), adrift, moss]
        assert_eq!(m.sel_id(), Some("adrift"));
        // 'm' matches both "M-VAVE's Felucca" (label) and "moss" (id+label)
        m.filter_char('m');
        assert_eq!(m.rows().len(), 2, "Felucca and Moss match 'm'");
        m.filter_char('o');
        assert_eq!(m.rows().len(), 1, "only Moss matches 'mo'");
        m.filter_char('s');
        assert_eq!(m.sel_id(), Some("moss"));
        m.filter_back();
        m.filter_back();
        m.filter_back();
        assert_eq!(m.rows().len(), 3, "back to the whole list");
    }

    #[test]
    fn typing_clears_the_selection_to_the_first_row_when_it_died() {
        let mut m = FwMenu::new(cat(), &[], vec![], Some("adrift".into()));
        m.filter_char('z');
        assert!(m.rows().is_empty(), "nothing matches z");
        assert_eq!(m.sel(), 0);
        m.filter_back();
        assert_eq!(
            m.rows().len(),
            3,
            "the list is back, the selection stays put"
        );
    }

    #[test]
    fn starring_moves_a_row_to_the_top_and_lists_it_in_the_favorites() {
        let mut m = FwMenu::new(cat(), &[], vec![], None);
        m.move_sel(2, 12); // the last row
        let favs = m.toggle_fav().unwrap();
        assert_eq!(favs, vec![m.rows()[0].id.clone()]);
        assert_eq!(m.sel(), 0, "the row followed its move to the top");
        assert!(m.rows()[0].fav);
        // unstar brings it back
        let favs = m.toggle_fav().unwrap();
        assert!(favs.is_empty());
    }

    #[test]
    fn the_download_mark_comes_from_the_local_list() {
        let m = FwMenu::new(cat(), &["felucca".into()], vec![], None);
        assert!(m.rows().iter().find(|r| r.id == "felucca").unwrap().local);
        assert!(!m.rows().iter().find(|r| r.id == "moss").unwrap().local);
    }

    #[test]
    fn the_selection_wraps_and_stays_visible() {
        let mut m = FwMenu::new(cat(), &[], vec![], None);
        for _ in 0..3 {
            m.move_sel(-1, 2);
        }
        assert_eq!(m.sel(), 0, "three up steps in a list of three");
        m.move_sel(1, 2);
        m.move_sel(1, 2);
        assert!(
            m.sel() >= m.top() && m.sel() < m.top() + 2,
            "the view scrolled to keep it"
        );
    }

    #[test]
    fn search_accepts_id_punctuation_and_backspaces_it() {
        let mut m = FwMenu::new(cat(), &[], vec![], None);
        for c in "m-v".chars() {
            m.filter_char(c);
        }
        assert_eq!(m.filter(), "m-v");
        assert_eq!(m.rows().len(), 1);
        assert_eq!(m.sel_id(), Some("felucca"), "label match");
        m.filter_char(' ');
        assert!(m.rows().is_empty(), "a trailing space narrows the search");
        m.filter_back();
        assert_eq!(m.rows().len(), 1, "backspace restores the match");
    }

    #[test]
    fn on_screen_keyboard_hits_letters_digits_and_special_keys() {
        let (mx, my) = (60, 30);
        let cell = |col: usize, row: usize| {
            (
                mx + KEY_X + col * KEY_PITCH + KEY_W / 2,
                my + KEY_Y + row * KEY_PITCH + KEY_H / 2,
            )
        };
        assert_eq!(search_key_at(0, 0, mx, my), None, "outside the menu");
        assert_eq!(
            search_key_at(cell(0, 0).0, cell(0, 0).1, mx, my),
            None,
            "left margin of the letter rows is inert"
        );
        assert_eq!(
            search_key_at(cell(1, 0).0, cell(1, 0).1, mx, my),
            Some(SearchKey::Char('A'))
        );
        assert_eq!(
            search_key_at(cell(13, 1).0, cell(13, 1).1, mx, my),
            Some(SearchKey::Char('Z'))
        );
        assert_eq!(
            search_key_at(cell(0, 2).0, cell(0, 2).1, mx, my),
            Some(SearchKey::Char('0'))
        );
        assert_eq!(
            search_key_at(cell(12, 2).0, cell(12, 2).1, mx, my),
            Some(SearchKey::Char('.'))
        );
        assert_eq!(
            search_key_at(cell(14, 2).0, cell(14, 2).1, mx, my),
            Some(SearchKey::Backspace)
        );
        assert_eq!(
            search_key_at(cell(15, 2).0, cell(15, 2).1, mx, my),
            Some(SearchKey::Clear)
        );
    }

    #[test]
    fn a_tap_picks_the_row_at_its_height() {
        let mut m = FwMenu::new(cat(), &[], vec![], None);
        let i = m.tap(1.4, 0);
        assert_eq!(i, Some(1));
        assert_eq!(m.sel(), 1, "the tap highlights the row it hit");
        assert_eq!(m.tap(9.0, 0), None, "below the list: nothing");
    }
}
