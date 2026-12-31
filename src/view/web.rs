use slint::{ComponentHandle, Global};

use super::View;
use super::history::Place;
use crate::host::{self, Frame, WebNews, WebPanel};
use crate::ui::Site;
use crate::with_view;

const ACCOUNT: &str = "https://www.spotify.com/";
const OUTSIDE: &str = "Cette page a besoin du composant WebView2 de Windows.";

impl View {
    pub(super) fn open_account_site(&mut self, section: &str) {
        let title = match section {
            "profile" => "Modifier le profil",
            "change-password" => "Changer le mot de passe",
            "privacy" => "Confidentialité",
            "notifications" => "Notifications",
            "apps" => "Applications connectées",
            _ => "Mon compte",
        };
        let region = region(&self.user.country);
        self.open_site(title, format!("{ACCOUNT}{region}account/{section}/"));
    }

    pub(super) fn open_site(&mut self, title: &'static str, address: String) {
        self.go(Place::Site { title, address });
    }

    pub(super) fn show_site(&mut self, title: &str, address: &str) {
        let site = Site::get(&self.window);
        site.set_title(title.into());
        site.set_host("".into());
        site.set_problem("".into());
        site.set_loading(true);
        self.web = None;
        let (Some(store), Some(handle)) = (&self.store, self.handle) else {
            site.set_problem(OUTSIDE.into());
            return;
        };
        self.web = WebPanel::open(handle, &store.web(), address, |news| {
            let _ = slint::invoke_from_event_loop(move || {
                with_view(|view| view.hear_from_site(news));
            });
        });
        match &self.web {
            Some(web) => web.place(self.web_frame),
            None => site.set_problem(OUTSIDE.into()),
        }
    }

    pub(super) fn close_site(&mut self) {
        if self.web.take().is_some()
            && let Some(handle) = self.handle
        {
            host::take_focus(handle);
        }
    }

    fn hear_from_site(&mut self, news: WebNews) {
        if self.web.is_none() {
            return;
        }
        let site = Site::get(&self.window);
        match news {
            WebNews::Loading(host) => {
                site.set_host(host.into());
                site.set_problem("".into());
            }
            WebNews::Loaded => site.set_loading(false),
            WebNews::Failed(reason) => {
                site.set_loading(false);
                site.set_problem(reason.into());
                self.web_frame = Frame::default();
                if let Some(web) = &self.web {
                    web.place(self.web_frame);
                }
            }
        }
    }

    pub(super) fn place_site(&mut self, [left, top, width, height]: [f32; 4]) {
        let scale = self.window.window().scale_factor();
        let pixels = |length: f32| {
            #[allow(clippy::cast_possible_truncation)]
            let pixels = (length * scale).round() as i32;
            pixels
        };
        self.web_frame = Frame {
            left: pixels(left),
            top: pixels(top),
            width: pixels(width),
            height: pixels(height),
        };
        if let Some(web) = &self.web {
            web.place(self.web_frame);
        }
    }

    pub(super) fn reload_site(&mut self) {
        let Place::Site { title, address } = self.history.current().clone() else {
            return;
        };
        let failed = !Site::get(&self.window).get_problem().is_empty();
        match &self.web {
            Some(web) if !failed => web.reload(),
            _ => self.show_site(title, &address),
        }
    }
}

fn region(country: &str) -> &'static str {
    match country {
        "FR" => "fr/",
        "BE" => "be-fr/",
        "CH" => "ch-fr/",
        "CA" => "ca-fr/",
        "LU" => "lu-fr/",
        "MA" => "ma-fr/",
        "DZ" => "dz-fr/",
        "TN" => "tn-fr/",
        _ => "",
    }
}
