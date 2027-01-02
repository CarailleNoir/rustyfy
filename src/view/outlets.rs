use slint::{Global, ModelRc, VecModel};

use super::View;
use crate::spotify::{self, OutletKind};
use crate::ui::{self, Outlet, Player};

impl View {
    pub(super) fn show_outlets(&self, outlets: Vec<spotify::Outlet>, awaited: Option<String>) {
        let player = Player::get(&self.window);
        let away = outlets.iter().find(|outlet| outlet.active && !outlet.own);
        player.set_volume_locked(away.is_some_and(|outlet| !outlet.adjustable));
        let elsewhere = away.map(|outlet| outlet.name.as_str()).unwrap_or_default();
        player.set_elsewhere(elsewhere.into());
        player.set_awaited(awaited.unwrap_or_default().into());
        let rows: Vec<Outlet> = outlets.into_iter().map(row).collect();
        player.set_outlets(ModelRc::new(VecModel::from(rows)));
    }
}

fn row(outlet: spotify::Outlet) -> Outlet {
    Outlet {
        id: outlet.id.into(),
        name: outlet.name.into(),
        kind: match outlet.kind {
            OutletKind::Computer => ui::OutletKind::Computer,
            OutletKind::Phone => ui::OutletKind::Phone,
            OutletKind::Tablet => ui::OutletKind::Tablet,
            OutletKind::Screen => ui::OutletKind::Screen,
            OutletKind::Speaker => ui::OutletKind::Speaker,
        },
        active: outlet.active,
        own: outlet.own,
    }
}
