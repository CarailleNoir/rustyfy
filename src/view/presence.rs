use std::time::{Duration, SystemTime};

use slint::Global;

use super::View;
use crate::discord::{self, Headline, Listening, Message, State, Style};
use crate::player::Program;
use crate::ui::{ActivityName, Discord, DiscordState};

impl View {
    pub(super) fn present_discord(&mut self) {
        let view = Discord::get(&self.window);
        let style = &self.settings.discord;
        view.set_enabled(style.enabled);
        view.set_headline(match style.headline {
            Headline::Application => ActivityName::Application,
            Headline::First => ActivityName::Title,
            Headline::Second => ActivityName::Artist,
        });
        view.set_first_line(style.first_line.as_str().into());
        view.set_second_line(style.second_line.as_str().into());
        view.set_cover(style.cover);
        view.set_progress(style.progress);
        view.set_when_paused(style.when_paused);
        view.set_link(style.link);
        view.set_link_label(style.link_label.as_str().into());
        view.set_application(style.application.as_str().into());
        view.set_built_in(!discord::APPLICATION.is_empty());
        self.tell_discord(Message::Style(Box::new(self.settings.discord.clone())));
        self.preview_discord();
    }

    pub(super) fn save_discord(&mut self) {
        let view = Discord::get(&self.window);
        self.settings.discord = Style {
            enabled: view.get_enabled(),
            headline: match view.get_headline() {
                ActivityName::Application => Headline::Application,
                ActivityName::Title => Headline::First,
                ActivityName::Artist => Headline::Second,
            },
            first_line: view.get_first_line().into(),
            second_line: view.get_second_line().into(),
            cover: view.get_cover(),
            progress: view.get_progress(),
            when_paused: view.get_when_paused(),
            link: view.get_link(),
            link_label: view.get_link_label().into(),
            application: view.get_application().trim().to_owned(),
        };
        self.settings.save();
        self.tell_discord(Message::Style(Box::new(self.settings.discord.clone())));
        self.preview_discord();
    }

    pub(super) fn update_discord(&mut self) {
        let listening = self.listening();
        self.tell_discord(Message::Listening(listening.map(Box::new)));
        self.preview_discord();
    }

    pub fn show_discord(&self, state: State) {
        Discord::get(&self.window).set_state(match state {
            State::Off => DiscordState::Off,
            State::Unnamed => DiscordState::Unnamed,
            State::Refused => DiscordState::Refused,
            State::Searching => DiscordState::Searching,
            State::Connected => DiscordState::Connected,
        });
    }

    fn tell_discord(&self, message: Message) {
        let _ = self.discord.send(message);
    }

    fn preview_discord(&self) {
        let view = Discord::get(&self.window);
        let style = &self.settings.discord;
        let listening = self.listening().unwrap_or_default();
        let (first, second) = (style.first(&listening), style.second(&listening));
        view.set_shown_name(
            match style.headline {
                Headline::Application => "Rustyfy",
                Headline::First => &first,
                Headline::Second => &second,
            }
            .into(),
        );
        view.set_shown_first(first.as_str().into());
        view.set_shown_second(second.as_str().into());
        view.set_shown_label(style.label().into());
    }

    fn listening(&self) -> Option<Listening> {
        let playback = &self.playback;
        let song = playback.program == Program::Music && !playback.title.is_empty();
        song.then(|| Listening {
            title: playback.title.clone(),
            artists: playback.artists.clone(),
            playlist: playback.context.name.clone(),
            uri: playback.uri.clone(),
            cover: playback.cover.clone(),
            duration: Duration::from_millis(playback.duration_ms),
            position: playback.position_ms.map(Duration::from_millis),
            playing: playback.playing,
            at: SystemTime::now(),
        })
    }
}
