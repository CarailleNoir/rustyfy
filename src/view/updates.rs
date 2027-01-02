use std::time::{Duration, Instant};

use slint::Global;

use super::View;
use crate::background;
use crate::settings::UpdatePolicy;
use crate::ui::{UpdateState, Updates};
use crate::update::{self, Release, UpdateError};
use crate::with_view;

const CHECK_INTERVAL: Duration = Duration::from_hours(6);

impl View {
    pub(super) fn follow_update_policy(&mut self) {
        let wanted = self.settings.introduced && self.settings.updates != UpdatePolicy::Never;
        if wanted && self.update_checked.is_none() {
            self.check_updates(false);
        }
    }

    pub(super) fn check_updates_again(&mut self) {
        let state = Updates::get(&self.window).get_state();
        let resting = matches!(state, UpdateState::Current | UpdateState::Failed);
        let old = self
            .update_checked
            .is_some_and(|checked| checked.elapsed() > CHECK_INTERVAL);
        if resting && old && self.settings.updates != UpdatePolicy::Never {
            self.check_updates(false);
        }
    }

    pub(super) fn check_updates(&mut self, asked: bool) {
        self.update_checked = Some(Instant::now());
        Updates::get(&self.window).set_state(UpdateState::Checking);
        background(update::latest, move |view, found| {
            view.receive_release(found, asked);
        });
    }

    fn receive_release(&mut self, found: Result<Option<Release>, UpdateError>, asked: bool) {
        let view = Updates::get(&self.window);
        match found {
            Ok(Some(release)) => {
                view.set_version(release.version.as_str().into());
                view.set_state(UpdateState::Available);
                let version = release.version.clone();
                self.release = Some(release);
                if self.settings.updates == UpdatePolicy::Automatic && update::AVAILABLE {
                    self.install_update();
                } else if !asked {
                    self.notify(&format!(
                        "Rustyfy {version} est disponible dans les paramètres"
                    ));
                }
            }
            Ok(None) => view.set_state(UpdateState::Current),
            Err(error) => {
                view.set_problem(error.to_string().into());
                view.set_state(UpdateState::Failed);
            }
        }
    }

    pub(super) fn install_update(&mut self) {
        let Some(release) = self.release.clone() else {
            return;
        };
        if !update::AVAILABLE {
            self.notify("Télécharge la nouvelle version sur la page GitHub de Rustyfy");
            return;
        }
        let view = Updates::get(&self.window);
        view.set_progress(0);
        view.set_state(UpdateState::Downloading);
        background(
            move || {
                let mut shown = 0;
                update::install(&release, |percent| {
                    if percent != shown {
                        shown = percent;
                        let _ = slint::invoke_from_event_loop(move || {
                            with_view(|view| {
                                Updates::get(&view.window).set_progress(percent.into());
                            });
                        });
                    }
                })
            },
            |view, outcome| {
                let updates = Updates::get(&view.window);
                match outcome {
                    Ok(()) => {
                        updates.set_state(UpdateState::Ready);
                        view.release = None;
                        view.notify("Mise à jour prête pour le prochain démarrage");
                    }
                    Err(error) => {
                        updates.set_problem(error.to_string().into());
                        updates.set_state(UpdateState::Failed);
                    }
                }
            },
        );
    }

    pub(super) fn restart(&mut self) {
        self.restarting.set(true);
        let _ = slint::quit_event_loop();
    }
}
