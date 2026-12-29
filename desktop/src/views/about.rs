use rune::{El, col, row};
use rune_kit::{ButtonVariant, Dialog, Kit};

use super::*;

/// The version people have, for the places that show it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://github.com/jyouturner/youtube-to-markdown/releases/latest";

/// Which version this is. Windows has no About window of its own, so the app draws one.
pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    Dialog::new("about-dialog", "About yt2md")
        .open(s.about)
        .width(420.0)
        .fit()
        .child(
            col()
                .w_full()
                .px(16.0)
                .pt(4.0)
                .pb(16.0)
                .gap(8.0)
                .child(text(format!("Version {VERSION}")).font(k.ty.ui_medium).color(k.c.text_base))
                .child(small(k, "Turns long videos into something you can read in a few minutes.").wrap())
                .child(small(k, "There are no automatic updates. The download page has the newest version. Free software under the GNU GPL, version 3.").wrap()),
        )
        .footer(
            row()
                .gap(8.0)
                .child(button(k, "about-releases", "Open the download page", ButtonVariant::Ghost, |_, tx| {
                    let _ = tx.open_url(RELEASES);
                }))
                .child(button(k, "about-close", "Close", ButtonVariant::Neutral, |s, _| s.about = false)),
        )
        .on_close(|s: &mut App| s.about = false)
        .build(k, layer);
}
