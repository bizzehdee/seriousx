//! The section "About" of the settings: the pages about SeriousX, which
//! open in the browser.

use crate::text;

/// A page, with its name and what it holds.
pub(crate) struct Page {
    pub(crate) name: &'static str,
    pub(crate) help: &'static str,
    pub(crate) address: &'static str,
}

/// The pages, in the order they are listed.
pub(crate) fn pages() -> [Page; 7] {
    [
        Page {
            name: text::about_website(),
            help: text::about_website_help(),
            address: "https://www.darrenhorrocks.co.uk/apps/seriousx/",
        },
        Page {
            name: text::about_privacy_policy(),
            help: text::about_privacy_policy_help(),
            address: "https://www.darrenhorrocks.co.uk/apps/seriousx/privacy/",
        },
        Page {
            name: text::about_report(),
            help: text::about_report_help(),
            address: "https://github.com/bizzehdee/seriousx/issues",
        },
        Page {
            name: text::about_releases(),
            help: text::about_releases_help(),
            address: "https://github.com/bizzehdee/seriousx/releases",
        },
        Page {
            name: text::about_source(),
            help: text::about_source_help(),
            address: "https://github.com/bizzehdee/seriousx",
        },
        Page {
            name: text::about_licence(),
            help: text::about_licence_help(),
            address: "https://github.com/bizzehdee/seriousx/blob/main/LICENSE",
        },
        Page {
            name: text::about_notice(),
            help: text::about_notice_help(),
            address: "https://github.com/bizzehdee/seriousx/blob/main/NOTICE",
        },
    ]
}
