use super::*;
use crate::pin_share::holder_of;

impl Tx<'_> {
    pub(super) fn show_after_close(&mut self, window: &WindowId, next: &TabId) {
        let behind = self.s.focus_order.first() != Some(window);
        let seen_elsewhere = holder_of(self.s, next).is_some_and(|page| {
            let holder = self.s.windows.get(&page.window_id);
            holder.is_some_and(|w| crate::tab_use::shown_in(self.s, w).contains(&page.id))
        });
        if behind && seen_elsewhere {
            self.activate_in_place(next);
        } else {
            self.activate(next);
        }
    }

    pub(in crate::actions) fn page_to_record<'t>(&'t self, tab: &'t Tab) -> &'t Tab {
        if !crate::tabs::is_blank_address(tab.saved_url()) {
            return tab;
        }
        self.s
            .tabs
            .values()
            .map(|copy| &**copy)
            .filter(|copy| {
                copy.id != tab.id
                    && copy.profile_id == tab.profile_id
                    && copy.pin_key() == tab.pin_key()
                    && !crate::tabs::is_blank_address(&copy.url)
            })
            .max_by_key(|copy| copy.last_active_at)
            .unwrap_or(tab)
    }
}
