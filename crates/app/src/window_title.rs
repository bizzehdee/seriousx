//! The window's title, "SeriousX - <title>", following the console's
//! messages that name the running title.

use std::{collections::HashMap, future::Future};

use tokio::sync::mpsc;

use crate::title_info::TitleInfo;

/// The window's title with nothing running.
pub(crate) const APP_TITLE: &str = "SeriousX";

/// The title ID the console sends for its dashboard, which TitleHub
/// gives no name for.
pub(crate) const DASHBOARD_ID: &str = "00000000";

/// What the window shows for the dashboard.
const DASHBOARD_NAME: &str = "Dashboard";

/// The window's title with `title` running, or none.
pub(crate) fn text(title: Option<&str>) -> String {
    match title {
        Some(title) => format!("{APP_TITLE} - {title}"),
        None => APP_TITLE.to_owned(),
    }
}

/// Takes the titles that the console names, in order, and gives `show`
/// what to show for each: "Dashboard" for the dashboard; the name, when it
/// is known in this session; else the title ID and then the name that
/// `name_of` finds. A name found after a newer title has arrived is kept
/// but not shown. Ends when the sender of `titles` is gone.
pub(crate) async fn follow<F, Fut>(
    mut titles: mpsc::UnboundedReceiver<TitleInfo>,
    name_of: F,
    show: impl Fn(String),
) where
    F: Fn(TitleInfo) -> Fut,
    Fut: Future<Output = Option<String>>,
{
    let mut names: HashMap<String, String> = HashMap::new();
    while let Some(title) = titles.recv().await {
        if title.id == DASHBOARD_ID {
            show(DASHBOARD_NAME.to_owned());
            continue;
        }
        if let Some(name) = names.get(&title.id) {
            show(name.clone());
            continue;
        }
        show(title.id.clone());
        let id = title.id.clone();
        if let Some(name) = name_of(title).await {
            if titles.is_empty() {
                show(name.clone());
            }
            names.insert(id, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use super::*;

    fn title(id: &str) -> TitleInfo {
        TitleInfo {
            id: id.to_owned(),
            package: None,
        }
    }

    #[test]
    fn the_title_text_names_the_app_and_the_title() {
        assert_eq!(text(None), "SeriousX");
        assert_eq!(text(Some("Contoso Racing")), "SeriousX - Contoso Racing");
    }

    /// What `follow` shows for `ids`, sent before it starts, with names
    /// for the IDs in `known`, and how often it asked.
    async fn shown(ids: &[&str], known: &[(&str, &str)]) -> (Vec<String>, usize) {
        let (sender, receiver) = mpsc::unbounded_channel();
        for id in ids {
            sender.send(title(id)).unwrap();
        }
        drop(sender);
        let shown = Rc::new(RefCell::new(Vec::new()));
        let asked = Rc::new(RefCell::new(0));
        let names: HashMap<String, String> = known
            .iter()
            .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
            .collect();
        follow(
            receiver,
            |title: TitleInfo| {
                *asked.borrow_mut() += 1;
                let name = names.get(&title.id).cloned();
                async move { name }
            },
            |text| shown.borrow_mut().push(text),
        )
        .await;
        let shown = shown.borrow().clone();
        let asked = *asked.borrow();
        (shown, asked)
    }

    #[tokio::test]
    async fn the_id_shows_until_the_name_is_found() {
        let (shown, _) = shown(&["0000000A"], &[("0000000A", "Contoso Racing")]).await;

        assert_eq!(shown, ["0000000A", "Contoso Racing"]);
    }

    #[tokio::test]
    async fn without_a_name_the_id_stays() {
        let (shown, _) = shown(&["0000000A"], &[]).await;

        assert_eq!(shown, ["0000000A"]);
    }

    #[tokio::test]
    async fn a_name_found_after_a_newer_title_is_not_shown_but_kept() {
        let known = [("0000000A", "Contoso Racing"), ("0000000B", "Home")];

        let (shown, asked) = shown(&["0000000A", "0000000B", "0000000A"], &known).await;

        assert_eq!(shown, ["0000000A", "0000000B", "Contoso Racing"]);
        assert_eq!(asked, 2);
    }

    #[tokio::test]
    async fn the_dashboard_shows_as_dashboard_without_asking() {
        let (shown, asked) = shown(&["00000000"], &[]).await;

        assert_eq!(shown, ["Dashboard"]);
        assert_eq!(asked, 0);
    }

    #[tokio::test]
    async fn a_title_after_the_dashboard_is_named() {
        let known = [("0000000A", "Contoso Racing")];

        let (shown, _) = shown(&["00000000", "0000000A"], &known).await;

        assert_eq!(shown, ["Dashboard", "0000000A", "Contoso Racing"]);
    }
}
