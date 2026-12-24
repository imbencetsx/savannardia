use super::*;

impl Tx<'_> {
    pub(in crate::actions) fn close_tabs_closed_elsewhere(&mut self, ids: &[TabId]) {
        let regular: Vec<TabId> = ids
            .iter()
            .filter(|id| self.s.tabs.contains_key(*id) && !self.s.in_pinned_container(id.as_str()))
            .cloned()
            .collect();
        self.close_tabs_recording(&regular, false, true);
    }

    pub(in crate::actions) fn close_synced_tabs(&mut self, ids: &[TabId]) {
        let batch = (ids.len() > 1).then(|| self.ids.next("batch"));
        let entries: Vec<ClosedTab> = ids
            .iter()
            .filter_map(|id| self.s.tabs.get(id))
            .map(|tab| (tab, self.page_to_record(tab)))
            .filter(|(tab, page)| tab.id == page.id || !ids.contains(&page.id))
            .filter(|(_, page)| !crate::tabs::is_blank_address(&page.url))
            .filter(|(_, page)| !crate::tabs::is_new_tab_url(&page.url))
            .map(|(tab, page)| ClosedTab {
                tab: page.snapshot(),
                restore_from: Some(page.history_key().to_string())
                    .filter(|key| key.as_str() != tab.id.as_str()),
                group: None,
                parents: Vec::new(),
                ..self.closed_entry(tab, batch.as_deref(), false)
            })
            .collect();
        self.close_tabs_recording(ids, false, false);
        if !entries.is_empty() {
            self.closed_mut().push_tabs(entries);
        }
    }
}
